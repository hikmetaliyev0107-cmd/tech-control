"""
Tech Control - SQLite Database Initialization & Migration Script.
Creates relational schema with foreign keys, WAL mode, indexes, and imports all existing data.
"""

import sqlite3
import json
import os
import uuid
from datetime import datetime

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
DATA_DIR = os.path.join(BASE_DIR, "data")
DB_PATH = os.path.join(DATA_DIR, "tech_control.db")
JSON_PATH = os.path.join(DATA_DIR, "db.json")

def get_connection():
    conn = sqlite3.connect(DB_PATH, timeout=15.0)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON;")
    conn.execute("PRAGMA journal_mode = WAL;")
    conn.execute("PRAGMA synchronous = NORMAL;")
    return conn

def create_schema(conn):
    cursor = conn.cursor()
    cursor.executescript("""
    CREATE TABLE IF NOT EXISTS users (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        role TEXT NOT NULL DEFAULT 'OPERATOR',
        phone TEXT DEFAULT '',
        avatar TEXT DEFAULT '🎬',
        password_hash TEXT DEFAULT '',
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS sessions (
        token TEXT PRIMARY KEY,
        user_id TEXT NOT NULL,
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS studios (
        id TEXT PRIMARY KEY,
        code TEXT NOT NULL,
        name TEXT NOT NULL,
        description TEXT DEFAULT ''
    );

    CREATE TABLE IF NOT EXISTS items (
        id TEXT PRIMARY KEY,
        code TEXT UNIQUE NOT NULL,
        category TEXT NOT NULL,
        name TEXT NOT NULL,
        unit_number INTEGER NOT NULL,
        total_units INTEGER NOT NULL,
        home_location TEXT REFERENCES studios(id),
        current_location TEXT REFERENCES studios(id),
        is_stationary INTEGER DEFAULT 0,
        current_holder_id TEXT REFERENCES users(id),
        status TEXT NOT NULL DEFAULT 'available',
        condition TEXT NOT NULL DEFAULT 'good',
        note TEXT DEFAULT '',
        photo_url TEXT,
        last_action_date TEXT,
        last_action_by TEXT
    );

    CREATE TABLE IF NOT EXISTS kits (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT DEFAULT '',
        icon TEXT DEFAULT '🎒',
        created_by TEXT,
        created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS kit_items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        kit_id TEXT REFERENCES kits(id) ON DELETE CASCADE,
        category TEXT NOT NULL,
        model_name TEXT NOT NULL,
        quantity INTEGER NOT NULL DEFAULT 1,
        UNIQUE(kit_id, category, model_name)
    );

    CREATE TABLE IF NOT EXISTS history (
        id TEXT PRIMARY KEY,
        action TEXT NOT NULL,
        item_code TEXT,
        item_name TEXT,
        unit_number INTEGER,
        user_id TEXT,
        user_name TEXT,
        from_user_id TEXT,
        from_user_name TEXT,
        to_user_id TEXT,
        to_user_name TEXT,
        from_location TEXT,
        studio_name TEXT,
        note TEXT,
        timestamp TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS damages (
        id TEXT PRIMARY KEY,
        item_code TEXT NOT NULL,
        item_name TEXT NOT NULL,
        unit_number INTEGER,
        reported_by_id TEXT,
        reported_by_name TEXT,
        responsible_user_id TEXT,
        responsible_user_name TEXT,
        severity TEXT NOT NULL,
        description TEXT DEFAULT '',
        photo_url TEXT,
        created_at TEXT NOT NULL,
        resolved INTEGER DEFAULT 0,
        resolved_at TEXT,
        resolved_by TEXT,
        resolve_note TEXT
    );

    CREATE INDEX IF NOT EXISTS idx_items_code ON items(code);
    CREATE INDEX IF NOT EXISTS idx_items_holder ON items(current_holder_id);
    CREATE INDEX IF NOT EXISTS idx_items_status ON items(status);
    CREATE INDEX IF NOT EXISTS idx_items_location ON items(current_location);
    CREATE INDEX IF NOT EXISTS idx_history_item ON history(item_code);
    CREATE INDEX IF NOT EXISTS idx_history_time ON history(timestamp DESC);
    CREATE INDEX IF NOT EXISTS idx_damages_item ON damages(item_code);
    CREATE INDEX IF NOT EXISTS idx_damages_resolved ON damages(resolved);
    """)
    conn.commit()

def migrate_from_json(conn):
    if not os.path.exists(JSON_PATH):
        print("JSON faylı tapılmadı:", JSON_PATH)
        return

    with open(JSON_PATH, "r", encoding="utf-8") as f:
        data = json.load(f)

    cursor = conn.cursor()

    # 1. Studios
    for s in data.get("studios", []):
        cursor.execute("""
            INSERT OR REPLACE INTO studios (id, code, name, description)
            VALUES (?, ?, ?, ?)
        """, (s["id"], s["code"], s["name"], s.get("description", "")))

    # 2. Users (assign roles: u1 = ADMIN, u8/u9 = OPERATOR/VIEWER)
    role_map = {
        "u1": ("ADMIN", "Admin / Rəhbər", "👑"),
        "u2": ("OPERATOR", "Operator 1", "📹"),
        "u3": ("OPERATOR", "Operator 2", "🎥"),
        "u4": ("OPERATOR", "Operator 3", "🎞️"),
        "u5": ("OPERATOR", "Operator 4", "📸"),
        "u6": ("OPERATOR", "İşıqçı / Texnik 1", "💡"),
        "u7": ("OPERATOR", "İşıqçı / Texnik 2", "🎙️"),
        "u8": ("OPERATOR", "Səs rejissoru / Texnik", "🎯"),
        "u9": ("OPERATOR", "Mobil / SMM Operator", "📱")
    }

    for u in data.get("users", []):
        uid = u["id"]
        role, name_default, ava_default = role_map.get(uid, ("OPERATOR", u.get("name", "İstifadəçi"), "👤"))
        name = u.get("name") or name_default
        cursor.execute("""
            INSERT OR REPLACE INTO users (id, name, role, phone, avatar, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
        """, (uid, name, role, u.get("phone", ""), ava_default, datetime.now().isoformat()))

    # 3. Items
    for item in data.get("items", []):
        category = item["category"]
        if category == "Filtr və aksesuarlar":
            category = "İşıq aksesuarları"
        
        cursor.execute("""
            INSERT OR REPLACE INTO items (
                id, code, category, name, unit_number, total_units,
                home_location, current_location, is_stationary, current_holder_id,
                status, condition, note, photo_url, last_action_date, last_action_by
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            item["id"],
            item["code"],
            category,
            item["name"],
            item["unit_number"],
            item["total_units"],
            item.get("home_location", "baza"),
            item.get("current_location", "baza"),
            1 if item.get("is_stationary") else 0,
            item.get("current_holder_id"),
            item.get("status", "available"),
            item.get("condition", "good"),
            item.get("note", ""),
            item.get("photo_url"),
            item.get("last_action_date", datetime.now().isoformat()),
            item.get("last_action_by", "Sistem")
        ))

    # 4. Default Kits
    default_kits = [
        {
            "id": "kit_std",
            "name": "STANDART ÇƏKİLİŞ PAKETİ",
            "description": "Sony FX3 + 24-70mm GM + 2x Batareya + Kamera Ştativi",
            "icon": "🎒",
            "items": [
                ("Kameralar", "Sony FX3", 1),
                ("Obyektivlər", "24–70 mm obyektiv", 1),
                ("Batareya və adapterlər", "FX3 batareya", 2),
                ("Ştativ və dayaqlar", "Kamera ştativi", 1)
            ]
        },
        {
            "id": "kit_pro",
            "name": "PREMIUM KİNO / SƏNƏDLİ DƏSTİ",
            "description": "Sony FX6 + 70-200mm + 2x FX6 Batareya + Hollyland",
            "icon": "🎬",
            "items": [
                ("Kameralar", "Sony FX6", 1),
                ("Obyektivlər", "70–200 mm obyektiv", 1),
                ("Batareya və adapterlər", "FX6 böyük batareya", 2),
                ("Simsiz ötürücülər", "Hollyland ötürücü", 1)
            ]
        },
        {
            "id": "kit_light",
            "name": "PORTATİV İŞIQ DƏSTİ",
            "description": "2x Litemons 300 Bi + 2x İşıq ştativi + 2x Kvadrat softbox",
            "icon": "💡",
            "items": [
                ("İşıqlar", "Litemons 300 Bi", 2),
                ("Ştativ və dayaqlar", "İşıq ştativi", 2),
                ("Softbox və modifikatorlar", "Kvadrat softbox (gridli)", 2)
            ]
        }
    ]

    for k in default_kits:
        cursor.execute("""
            INSERT OR REPLACE INTO kits (id, name, description, icon, created_by, created_at)
            VALUES (?, ?, ?, ?, 'Admin', ?)
        """, (k["id"], k["name"], k["description"], k["icon"], datetime.now().isoformat()))

        cursor.execute("DELETE FROM kit_items WHERE kit_id = ?", (k["id"],))
        for cat, model, qty in k["items"]:
            cursor.execute("""
                INSERT INTO kit_items (kit_id, category, model_name, quantity)
                VALUES (?, ?, ?, ?)
            """, (k["id"], cat, model, qty))

    # 5. History
    for h in data.get("history", []):
        cursor.execute("""
            INSERT OR REPLACE INTO history (
                id, action, item_code, item_name, unit_number,
                user_id, user_name, from_user_id, from_user_name,
                to_user_id, to_user_name, from_location, studio_name, note, timestamp
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            h.get("id", str(uuid.uuid4())),
            h.get("action", "unknown"),
            h.get("item_code"),
            h.get("item_name"),
            h.get("unit_number"),
            h.get("user_id"),
            h.get("user_name"),
            h.get("from_user_id"),
            h.get("from_user_name"),
            h.get("to_user_id"),
            h.get("to_user_name"),
            h.get("from_location"),
            h.get("studio_name"),
            h.get("note"),
            h.get("timestamp", datetime.now().isoformat())
        ))

    # 6. Damages
    for d in data.get("damages", []):
        cursor.execute("""
            INSERT OR REPLACE INTO damages (
                id, item_code, item_name, unit_number,
                reported_by_id, reported_by_name, responsible_user_id, responsible_user_name,
                severity, description, photo_url, created_at, resolved, resolved_at, resolved_by, resolve_note
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            d.get("id", str(uuid.uuid4())),
            d.get("item_code"),
            d.get("item_name"),
            d.get("unit_number"),
            d.get("reported_by_id"),
            d.get("reported_by_name"),
            d.get("responsible_user_id"),
            d.get("responsible_user_name"),
            d.get("severity", "Zədə"),
            d.get("description", ""),
            d.get("photo_url"),
            d.get("created_at", datetime.now().isoformat()),
            1 if d.get("resolved") else 0,
            d.get("resolved_at"),
            d.get("resolved_by"),
            d.get("resolve_note")
        ))

    conn.commit()
    print("SQLite miqrasiyası tamamlandı!")

if __name__ == "__main__":
    conn = get_connection()
    create_schema(conn)
    migrate_from_json(conn)
    
    # Verify counts
    c = conn.cursor()
    c.execute("SELECT COUNT(*) FROM items")
    print("Avadanlıq sayı:", c.fetchone()[0])
    c.execute("SELECT COUNT(*) FROM users")
    print("İstifadəçi sayı:", c.fetchone()[0])
    c.execute("SELECT COUNT(*) FROM studios")
    print("Studiya sayı:", c.fetchone()[0])
    c.execute("SELECT COUNT(*) FROM kits")
    print("Dəst sayı:", c.fetchone()[0])
    conn.close()
