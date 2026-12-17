"""
Tech Control - Production Backend Server (FastAPI + SQLite + Atomic Transactions)
Designed for multi-user equipment management, kit bundles, peer-to-peer handover, and audit logging.
"""

import os
import sqlite3
import json
import uuid
import shutil
import hashlib
import secrets
import threading
import tempfile
import zlib
from datetime import datetime
from typing import Optional, List, Dict, Any
from fastapi import FastAPI, HTTPException, UploadFile, File, Form, Depends, Request, Header
from fastapi.staticfiles import StaticFiles
from fastapi.responses import FileResponse, JSONResponse
from fastapi.middleware.cors import CORSMiddleware
from pydantic import BaseModel

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
DATA_DIR = os.path.join(BASE_DIR, "data")
UPLOADS_DIR = os.path.join(BASE_DIR, "uploads")
STATIC_DIR = os.path.join(BASE_DIR, "static")
DB_PATH = os.path.join(DATA_DIR, "tech_control.db")
APK_PATH = os.path.join(BASE_DIR, "TechControl.apk")

os.makedirs(DATA_DIR, exist_ok=True)
os.makedirs(UPLOADS_DIR, exist_ok=True)
os.makedirs(STATIC_DIR, exist_ok=True)

app = FastAPI(title="Tech Control API", version="2.0.0")

@app.get("/health")
def health_check():
    return {"status": "ok", "app": "Tech Control", "app_version": "18.1", "cloud_persistence": bool(os.environ.get("DATABASE_URL"))}

app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)

def get_db():
    conn = sqlite3.connect(DB_PATH, timeout=20.0)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON;")
    return conn

def init_migrations():
    """Safely ensure auth columns, WAL mode & sessions table exist on existing databases."""
    if not os.path.exists(DB_PATH):
        return
    conn = get_db()
    c = conn.cursor()
    try:
        conn.execute("PRAGMA journal_mode = WAL;")
        conn.execute("PRAGMA synchronous = NORMAL;")
        cols = [r[1] for r in c.execute("PRAGMA table_info(users)").fetchall()]
        if "password_hash" not in cols:
            c.execute("ALTER TABLE users ADD COLUMN password_hash TEXT DEFAULT ''")

        item_cols = [r[1] for r in c.execute("PRAGMA table_info(items)").fetchall()]
        if "active_kit_id" not in item_cols:
            c.execute("ALTER TABLE items ADD COLUMN active_kit_id TEXT DEFAULT NULL")
        if "active_kit_name" not in item_cols:
            c.execute("ALTER TABLE items ADD COLUMN active_kit_name TEXT DEFAULT NULL")

        c.execute("""
            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                created_at TEXT NOT NULL
            )
        """)
        c.execute("""
            CREATE TABLE IF NOT EXISTS chat_messages (
                id TEXT PRIMARY KEY,
                channel TEXT NOT NULL DEFAULT 'general',
                sender_id TEXT NOT NULL,
                sender_name TEXT NOT NULL,
                sender_role TEXT DEFAULT 'OPERATOR',
                sender_avatar TEXT DEFAULT '👤',
                message TEXT DEFAULT '',
                photo_url TEXT,
                item_code TEXT,
                item_name TEXT,
                media_type TEXT,
                media_url TEXT,
                file_name TEXT,
                file_size INTEGER DEFAULT 0,
                duration_sec INTEGER DEFAULT 0,
                created_at TEXT NOT NULL
            )
        """)
        chat_cols = [r[1] for r in c.execute("PRAGMA table_info(chat_messages)").fetchall()]
        for col_name, col_def in [
            ("media_type", "TEXT"),
            ("media_url", "TEXT"),
            ("file_name", "TEXT"),
            ("file_size", "INTEGER DEFAULT 0"),
            ("duration_sec", "INTEGER DEFAULT 0"),
        ]:
            if col_name not in chat_cols:
                c.execute(f"ALTER TABLE chat_messages ADD COLUMN {col_name} {col_def}")

        c.execute("CREATE INDEX IF NOT EXISTS idx_chat_channel_time ON chat_messages (channel, created_at)")

        # Consolidate legacy 'baza' studio into S1 if S1 exists (never touches users/passwords/roles/avatars)
        if c.execute("SELECT 1 FROM studios WHERE id = 's1'").fetchone():
            c.execute("UPDATE items SET home_location = 's1' WHERE home_location = 'baza'")
            c.execute("UPDATE items SET current_location = 's1' WHERE current_location = 'baza'")
            c.execute("DELETE FROM studios WHERE id = 'baza'")

        conn.commit()
    finally:
        conn.close()

def checkpoint_wal(conn):
    try:
        conn.execute("PRAGMA wal_checkpoint(PASSIVE)")
    except Exception:
        pass

DATABASE_URL = (os.environ.get("DATABASE_URL") or "").strip()
_CLOUD_SYNC_LOCK = threading.Lock()
try:
    import psycopg
except ImportError:
    psycopg = None

def _pg_connect():
    if not DATABASE_URL or psycopg is None:
        return None
    dsn = DATABASE_URL
    if dsn.startswith("postgres://"):
        dsn = "postgresql://" + dsn[len("postgres://"):]
    return psycopg.connect(dsn, autocommit=True)

def restore_db_from_cloud():
    """Restore SQLite database snapshot from persistent PostgreSQL on startup if configured."""
    if not DATABASE_URL or psycopg is None:
        return
    try:
        with _pg_connect() as pg:
            with pg.cursor() as pcur:
                pcur.execute("""
                    CREATE TABLE IF NOT EXISTS tc_db_snapshots (
                        id INTEGER PRIMARY KEY,
                        compressed_db BYTEA NOT NULL,
                        updated_at TEXT NOT NULL
                    )
                """)
                row = pcur.execute("SELECT compressed_db FROM tc_db_snapshots WHERE id = 1").fetchone()
                if row and row[0]:
                    raw = zlib.decompress(bytes(row[0]))
                    if len(raw) >= 100 and raw.startswith(b"SQLite format 3\x00"):
                        tmp_path = DB_PATH + ".cloud_tmp"
                        with open(tmp_path, "wb") as f:
                            f.write(raw)
                        test_conn = sqlite3.connect(tmp_path)
                        u_cnt = test_conn.execute("SELECT COUNT(*) FROM users").fetchone()[0]
                        test_conn.close()
                        if u_cnt > 0:
                            for suf in ("-wal", "-shm"):
                                if os.path.exists(DB_PATH + suf):
                                    os.remove(DB_PATH + suf)
                            shutil.move(tmp_path, DB_PATH)
                            print("Cloud DB snapshot restored successfully.")
                        else:
                            os.remove(tmp_path)
                        return
        # No cloud snapshot yet: push current bundled DB as initial persistent baseline
        sync_db_to_cloud()
    except Exception as e:
        print(f"[WARN] Cloud DB restore skipped: {e}")

def sync_db_to_cloud():
    """Create a consistent SQLite backup and persist compressed snapshot to PostgreSQL."""
    if not DATABASE_URL or psycopg is None or not os.path.exists(DB_PATH):
        return
    if not _CLOUD_SYNC_LOCK.acquire(blocking=True, timeout=10):
        return
    tmp_fd, tmp_path = tempfile.mkstemp(prefix="tc_snap_", suffix=".db")
    os.close(tmp_fd)
    try:
        src = sqlite3.connect(DB_PATH, timeout=20.0)
        dst = sqlite3.connect(tmp_path)
        try:
            src.backup(dst)
        finally:
            dst.close()
            src.close()
        with open(tmp_path, "rb") as f:
            payload = zlib.compress(f.read(), level=6)
        now = datetime.now().isoformat(timespec="seconds")
        with _pg_connect() as pg:
            with pg.cursor() as pcur:
                pcur.execute("""
                    CREATE TABLE IF NOT EXISTS tc_db_snapshots (
                        id INTEGER PRIMARY KEY,
                        compressed_db BYTEA NOT NULL,
                        updated_at TEXT NOT NULL
                    )
                """)
                pcur.execute(
                    """
                    INSERT INTO tc_db_snapshots (id, compressed_db, updated_at)
                    VALUES (1, %s, %s)
                    ON CONFLICT (id) DO UPDATE SET
                        compressed_db = EXCLUDED.compressed_db,
                        updated_at = EXCLUDED.updated_at
                    """,
                    (payload, now),
                )
    except Exception as e:
        print(f"[WARN] Cloud DB sync failed: {e}")
    finally:
        if os.path.exists(tmp_path):
            try:
                os.remove(tmp_path)
            except Exception:
                pass
        _CLOUD_SYNC_LOCK.release()

restore_db_from_cloud()
init_migrations()

def hash_password(password: str) -> str:
    salt = secrets.token_hex(16)
    dk = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt.encode("utf-8"), 100_000).hex()
    return f"{salt}${dk}"

def verify_password(password: str, stored_hash: str) -> bool:
    if not stored_hash or "$" not in stored_hash:
        return False
    try:
        salt, dk_hex = stored_hash.split("$", 1)
        computed = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt.encode("utf-8"), 100_000).hex()
        return secrets.compare_digest(computed, dk_hex)
    except Exception:
        return False

def sanitize_user(u_dict: Dict[str, Any]) -> Dict[str, Any]:
    """Never leak password_hash to API responses; expose has_password flag instead."""
    pw = u_dict.pop("password_hash", "") or ""
    u_dict["has_password"] = bool(pw)
    return u_dict

def resolve_session_user(token: Optional[str]) -> Optional[Dict[str, Any]]:
    if not token:
        return None
    conn = get_db()
    c = conn.cursor()
    try:
        row = c.execute("""
            SELECT u.* FROM sessions s
            JOIN users u ON u.id = s.user_id
            WHERE s.token = ?
        """, (token,)).fetchone()
        return dict(row) if row else None
    finally:
        conn.close()

def get_authenticated_user(x_auth_token: Optional[str] = Header(None)) -> Dict[str, Any]:
    user = resolve_session_user(x_auth_token)
    if not user:
        raise HTTPException(status_code=401, detail="Sessiya tapılmadı — zəhmət olmasa şifrə ilə daxil olun")
    return user

def require_admin_user(auth_user: Dict[str, Any] = Depends(get_authenticated_user)) -> Dict[str, Any]:
    if auth_user.get("role") != "ADMIN":
        raise HTTPException(status_code=403, detail="Bu əməliyyat üçün yalnız ADMIN icazəsi tələb olunur")
    return auth_user

# Pydantic Schemas
class CheckoutReq(BaseModel):
    item_code: str
    user_id: str
    note: Optional[str] = ""

class HandoverReq(BaseModel):
    item_code: str
    from_user_id: Optional[str] = None
    to_user_id: str
    condition_confirmed: bool = True
    damage_note: Optional[str] = ""
    damage_photo_url: Optional[str] = None

class ReturnReq(BaseModel):
    item_code: str
    user_id: str
    studio_id: str = "s1"
    condition_status: Optional[str] = "good"
    damage_note: Optional[str] = ""
    damage_photo_url: Optional[str] = None

class KitCheckoutReq(BaseModel):
    kit_id: str
    user_id: str

class KitReturnReq(BaseModel):
    kit_id: str
    studio_id: str = "s1"
    note: Optional[str] = ""

class ResolveDamageReq(BaseModel):
    damage_id: str
    user_id: str
    note: Optional[str] = ""

class KitItemModel(BaseModel):
    category: str
    model_name: str
    quantity: int

class CreateKitReq(BaseModel):
    name: str
    description: str
    icon: Optional[str] = "🎒"
    user_id: str
    items: List[KitItemModel]

class KitAddItemsReq(BaseModel):
    items: List[KitItemModel]

class KitRemoveItemReq(BaseModel):
    model_name: str

class CreateItemReq(BaseModel):
    name: str
    category: str
    code_prefix: str
    count: int = 1
    home_location: str = "s1"
    is_stationary: bool = False
    note: Optional[str] = ""
    user_id: str

class UpdateItemStatusReq(BaseModel):
    item_code: str
    status: str # available, maintenance, damaged, retired
    condition: Optional[str] = "good"
    note: Optional[str] = ""
    user_id: str

class UpdateUsersReq(BaseModel):
    users: List[Dict[str, Any]]

class LoginReq(BaseModel):
    user_id: str
    password: str

class ChangePasswordReq(BaseModel):
    current_password: Optional[str] = ""
    new_password: str

class AdminResetPasswordReq(BaseModel):
    target_user_id: str

class BulkCheckoutReq(BaseModel):
    item_codes: List[str]
    note: Optional[str] = ""

class BulkReturnReq(BaseModel):
    item_codes: List[str]
    studio_id: str = "s1"
    note: Optional[str] = ""

class BulkHandoverReq(BaseModel):
    item_codes: List[str]
    note: Optional[str] = ""

class SendChatReq(BaseModel):
    channel: str = "general"
    message: Optional[str] = ""
    photo_url: Optional[str] = None
    media_type: Optional[str] = None
    media_url: Optional[str] = None
    file_name: Optional[str] = None
    file_size: Optional[int] = 0
    duration_sec: Optional[int] = 0
    item_code: Optional[str] = None
    item_name: Optional[str] = None

# ==================== AUTHENTICATION API ====================

@app.post("/api/auth/login")
def auth_login(req: LoginReq):
    pw = (req.password or "").strip()
    if len(pw) < 4:
        raise HTTPException(status_code=400, detail="Şifrə ən azı 4 simvol olmalıdır")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("SELECT * FROM users WHERE id = ?", (req.user_id,))
        row = c.fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="İstifadəçi tapılmadı")

        user = dict(row)
        stored_hash = user.get("password_hash") or ""
        first_setup = False

        if not stored_hash:
            # First-time setup: user creates their own password
            new_hash = hash_password(pw)
            c.execute("UPDATE users SET password_hash = ? WHERE id = ?", (new_hash, user["id"]))
            user["password_hash"] = new_hash
            first_setup = True
        else:
            if not verify_password(pw, stored_hash):
                raise HTTPException(status_code=401, detail="Şifrə yanlışdır! Başqa istifadəçinin hesabına daxil ola bilməzsiniz.")

        token = secrets.token_urlsafe(32)
        c.execute("INSERT INTO sessions (token, user_id, created_at) VALUES (?, ?, ?)", (token, user["id"], now))
        conn.commit()
        checkpoint_wal(conn)
        return {
            "success": True,
            "token": token,
            "first_setup": first_setup,
            "user": sanitize_user(user)
        }
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.get("/api/auth/me")
def auth_me(auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    return {"success": True, "user": sanitize_user(dict(auth_user))}

@app.post("/api/auth/change-password")
def auth_change_password(req: ChangePasswordReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    new_pw = (req.new_password or "").strip()
    if len(new_pw) < 4:
        raise HTTPException(status_code=400, detail="Yeni şifrə ən azı 4 simvol olmalıdır")

    stored_hash = auth_user.get("password_hash") or ""
    if stored_hash:
        if not verify_password((req.current_password or "").strip(), stored_hash):
            raise HTTPException(status_code=401, detail="Mövcud şifrə yanlışdır!")

    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("UPDATE users SET password_hash = ? WHERE id = ?", (hash_password(new_pw), auth_user["id"]))
        conn.commit()
        checkpoint_wal(conn)
        return {"success": True, "message": "Şifrəniz uğurla yeniləndi 🔒"}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/auth/admin-reset-password")
def auth_admin_reset_password(req: AdminResetPasswordReq, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("SELECT name FROM users WHERE id = ?", (req.target_user_id,))
        target = c.fetchone()
        if not target:
            raise HTTPException(status_code=404, detail="İstifadəçi tapılmadı")
        c.execute("UPDATE users SET password_hash = '' WHERE id = ?", (req.target_user_id,))
        c.execute("DELETE FROM sessions WHERE user_id = ?", (req.target_user_id,))
        conn.commit()
        return {"success": True, "message": f"{target['name']} üçün şifrə sıfırlandı (növbəti girişdə yeni şifrə qoyacaq)"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/auth/logout")
def auth_logout(x_auth_token: Optional[str] = Header(None)):
    if x_auth_token:
        conn = get_db()
        try:
            conn.execute("DELETE FROM sessions WHERE token = ?", (x_auth_token,))
            conn.commit()
        finally:
            conn.close()
    return {"success": True}

# ==================== CORE STATE API ====================

@app.get("/api/state")
def get_state(x_auth_token: Optional[str] = Header(None)):
    auth_user = resolve_session_user(x_auth_token)
    is_admin = bool(auth_user and auth_user.get("role") == "ADMIN")
    conn = get_db()
    c = conn.cursor()
    
    # Studios
    c.execute("SELECT * FROM studios ORDER BY id")
    studios = [dict(row) for row in c.fetchall()]
    
    # Users (never expose password_hash)
    c.execute("SELECT * FROM users ORDER BY id")
    users = [sanitize_user(dict(row)) for row in c.fetchall()]
    
    # Items
    c.execute("SELECT * FROM items ORDER BY category, name, unit_number")
    items = []
    for row in c.fetchall():
        d = dict(row)
        d["is_stationary"] = bool(d["is_stationary"])
        items.append(d)
        
    # Kits with their components and live availability calculation
    c.execute("SELECT * FROM kits ORDER BY created_at DESC")
    kits = []
    for k in c.fetchall():
        kit_dict = dict(k)
        c.execute("SELECT category, model_name, quantity FROM kit_items WHERE kit_id = ?", (kit_dict["id"],))
        kit_items = [dict(r) for r in c.fetchall()]
        kit_dict["items"] = kit_items
        
        # Check live availability
        is_fully_available = True
        missing_summary = []
        for ki in kit_items:
            c.execute("""
                SELECT COUNT(*) FROM items 
                WHERE name = ? AND status = 'available'
            """, (ki["model_name"],))
            avail_cnt = c.fetchone()[0]
            if avail_cnt < ki["quantity"]:
                is_fully_available = False
                missing_summary.append({
                    "model": ki["model_name"],
                    "needed": ki["quantity"],
                    "available": avail_cnt
                })
        kit_dict["is_available"] = is_fully_available
        kit_dict["missing_items"] = missing_summary
        kits.append(kit_dict)
        
    # Damages
    c.execute("SELECT * FROM damages ORDER BY created_at DESC")
    damages = []
    for d in c.fetchall():
        dd = dict(d)
        dd["resolved"] = bool(dd["resolved"])
        damages.append(dd)
        
    # History (ONLY exposed to ADMIN users)
    history = []
    if is_admin:
        c.execute("SELECT * FROM history ORDER BY timestamp DESC LIMIT 250")
        history = [dict(row) for row in c.fetchall()]
    
    # Calculated stats
    total_items = len(items)
    in_use_count = sum(1 for i in items if i["status"] == "in_use")
    available_count = sum(1 for i in items if i["status"] == "available")
    damaged_count = sum(1 for d in damages if not d["resolved"])

    chat_meta = None
    if auth_user:
        uid = auth_user["id"]
        c.execute("""
            SELECT id, channel, sender_id, created_at
            FROM chat_messages
            WHERE channel = 'general' OR channel LIKE ? OR channel LIKE ?
            ORDER BY created_at DESC
            LIMIT 1
        """, (f"dm:{uid}:%", f"dm:%:{uid}"))
        latest_chat = c.fetchone()
        c.execute("""
            SELECT COUNT(*) FROM chat_messages
            WHERE channel = 'general' OR channel LIKE ? OR channel LIKE ?
        """, (f"dm:{uid}:%", f"dm:%:{uid}"))
        total_chat = c.fetchone()[0]
        chat_meta = {
            "total": total_chat,
            "latest_id": latest_chat["id"] if latest_chat else "",
            "latest_at": latest_chat["created_at"] if latest_chat else "",
            "latest_sender_id": latest_chat["sender_id"] if latest_chat else "",
            "latest_channel": latest_chat["channel"] if latest_chat else ""
        }
    
    conn.close()
    
    return {
        "app_version": "18.1",
        "studios": studios,
        "users": users,
        "items": items,
        "kits": kits,
        "damages": damages,
        "history": history,
        "chat_meta": chat_meta,
        "stats": {
            "total": total_items,
            "in_use": in_use_count,
            "available": available_count,
            "damaged": damaged_count
        }
    }

# ==================== ONE-TOUCH CHECKOUT ====================

@app.post("/api/action/checkout")
def action_checkout(req: CheckoutReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində avadanlıq götürmək olmaz")
    if req.user_id and req.user_id != auth_user["id"]:
        raise HTTPException(status_code=403, detail="Başqa istifadəçinin adından avadanlıq götürə bilməzsiniz!")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        # Atomic lock check
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (req.item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        if item["status"] != "available":
            holder = item["current_holder_id"]
            c.execute("SELECT name FROM users WHERE id = ?", (holder,))
            u = c.fetchone()
            h_name = u["name"] if u else "digər şəxs"
            raise HTTPException(status_code=409, detail=f"Bu avadanlıq artıq götürülüb! (Hazırda {h_name}-dadır)")
            
        user = auth_user
            
        c.execute("""
            UPDATE items 
            SET status = 'in_use',
                current_holder_id = ?,
                active_kit_id = NULL,
                active_kit_name = NULL,
                last_action_date = ?,
                last_action_by = ?
            WHERE code = ?
        """, (user["id"], now, user["name"], req.item_code))
        
        log_id = str(uuid.uuid4())
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                user_id, user_name, from_location, note, timestamp
            ) VALUES (?, 'checkout', ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            log_id, item["code"], item["name"], item["unit_number"],
            user["id"], user["name"], item["current_location"], req.note, now
        ))
        
        conn.commit()
        return {"success": True, "message": f"{item['name']} #{item['unit_number']} uğurla götürüldü"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== PEER-TO-PEER HANDOVER ====================

@app.post("/api/action/handover")
def action_handover(req: HandoverReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində təhvil almaq olmaz")
    if req.to_user_id and req.to_user_id != auth_user["id"]:
        raise HTTPException(status_code=403, detail="Başqa istifadəçinin adından təhvil ala bilməzsiniz!")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (req.item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        to_user = auth_user
            
        prev_holder_id = item["current_holder_id"]
        from_name = "S1 Anbar"
        if prev_holder_id:
            c.execute("SELECT name FROM users WHERE id = ?", (prev_holder_id,))
            u = c.fetchone()
            if u:
                from_name = u["name"]
                
        # If defect reported during handover, log it holding the previous owner responsible!
        if req.damage_note or req.damage_photo_url:
            dmg_id = str(uuid.uuid4())
            c.execute("""
                INSERT INTO damages (
                    id, item_code, item_name, unit_number,
                    reported_by_id, reported_by_name,
                    responsible_user_id, responsible_user_name,
                    severity, description, photo_url, created_at, resolved
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'Təhvil qüsuru', ?, ?, ?, 0)
            """, (
                dmg_id, item["code"], item["name"], item["unit_number"],
                to_user["id"], to_user["name"],
                prev_holder_id, from_name,
                req.damage_note or "Təhvil zamanı qüsur qeydə alındı",
                req.damage_photo_url, now
            ))
            c.execute("UPDATE items SET condition = 'minor_defect' WHERE code = ?", (item["code"],))
            
        c.execute("""
            UPDATE items
            SET status = 'in_use',
                current_holder_id = ?,
                active_kit_id = NULL,
                active_kit_name = NULL,
                last_action_date = ?,
                last_action_by = ?
            WHERE code = ?
        """, (to_user["id"], now, f"{to_user['name']} (Təhvil aldı: {from_name})", item["code"]))
        
        log_id = str(uuid.uuid4())
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                from_user_id, from_user_name, to_user_id, to_user_name,
                note, timestamp
            ) VALUES (?, 'handover', ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            log_id, item["code"], item["name"], item["unit_number"],
            prev_holder_id, from_name, to_user["id"], to_user["name"],
            req.damage_note, now
        ))
        
        conn.commit()
        return {"success": True, "message": f"Məsuliyyət rəsmi olaraq {to_user['name']} üzərinə keçdi"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== RETURN GEAR ====================

@app.post("/api/action/return")
def action_return(req: ReturnReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (req.item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")

        if item["current_holder_id"] and item["current_holder_id"] != auth_user["id"] and auth_user.get("role") != "ADMIN":
            raise HTTPException(status_code=403, detail="Bu avadanlıq başqasının üzərindədir — yalnız sahibi və ya Admin qaytara bilər")
            
        user = auth_user
        user_name = user["name"]
        
        c.execute("SELECT * FROM studios WHERE id = ?", (req.studio_id,))
        studio = c.fetchone()
        studio_name = studio["name"] if studio else "S1 — Fatimiyyə"
        
        if req.damage_note or req.damage_photo_url or req.condition_status != "good":
            dmg_id = str(uuid.uuid4())
            c.execute("""
                INSERT INTO damages (
                    id, item_code, item_name, unit_number,
                    reported_by_id, reported_by_name,
                    responsible_user_id, responsible_user_name,
                    severity, description, photo_url, created_at, resolved
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'Qaytarılma zədəsi', ?, ?, ?, 0)
            """, (
                dmg_id, item["code"], item["name"], item["unit_number"],
                user["id"] if user else None, user_name,
                user["id"] if user else None, user_name,
                req.damage_note or "Qaytarılmada qüsur qeydə alındı",
                req.damage_photo_url, now
            ))
            c.execute("UPDATE items SET condition = ? WHERE code = ?", (req.condition_status or "minor_defect", item["code"]))
            
        c.execute("""
            UPDATE items
            SET status = 'available',
                current_holder_id = NULL,
                active_kit_id = NULL,
                active_kit_name = NULL,
                current_location = ?,
                last_action_date = ?,
                last_action_by = ?
            WHERE code = ?
        """, (req.studio_id, now, f"{user_name} ({studio_name} qaytardı)", item["code"]))
        
        log_id = str(uuid.uuid4())
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                user_id, user_name, studio_name, note, timestamp
            ) VALUES (?, 'return', ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            log_id, item["code"], item["name"], item["unit_number"],
            user["id"] if user else None, user_name, studio_name, req.damage_note, now
        ))
        
        conn.commit()
        return {"success": True, "message": f"{item['name']} #{item['unit_number']} {studio_name} qaytarıldı"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== BULK CHECKOUT / RETURN / HANDOVER ====================

@app.post("/api/action/bulk-checkout")
def action_bulk_checkout(req: BulkCheckoutReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində avadanlıq götürmək olmaz")
    codes = [c.strip() for c in (req.item_codes or []) if c and c.strip()]
    if not codes:
        raise HTTPException(status_code=400, detail="Heç bir avadanlıq seçilməyib")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        items_to_take = []
        for code in codes:
            c.execute("SELECT * FROM items WHERE code = ?", (code,))
            item = c.fetchone()
            if not item:
                raise HTTPException(status_code=404, detail=f"Avadanlıq tapılmadı: {code}")
            if item["status"] != "available":
                raise HTTPException(status_code=409, detail=f"'{item['name']}' ({code}) artıq istifadədədir")
            items_to_take.append(item)

        for item in items_to_take:
            c.execute("""
                UPDATE items
                SET status = 'in_use',
                    current_holder_id = ?,
                    active_kit_id = NULL,
                    active_kit_name = NULL,
                    last_action_date = ?,
                    last_action_by = ?
                WHERE code = ?
            """, (auth_user["id"], now, auth_user["name"], item["code"]))

            c.execute("""
                INSERT INTO history (
                    id, action, item_code, item_name, unit_number,
                    user_id, user_name, from_location, note, timestamp
                ) VALUES (?, 'checkout', ?, ?, ?, ?, ?, ?, ?, ?)
            """, (
                str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
                auth_user["id"], auth_user["name"], item["current_location"],
                req.note or f"Toplu götürülmə ({len(items_to_take)} ədəd)", now
            ))

        conn.commit()
        return {"success": True, "count": len(items_to_take), "message": f"{len(items_to_take)} ədəd avadanlıq bir dəfəlik adınıza keçirildi!"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/action/bulk-return")
def action_bulk_return(req: BulkReturnReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    codes = [c.strip() for c in (req.item_codes or []) if c and c.strip()]
    if not codes:
        raise HTTPException(status_code=400, detail="Qaytarılacaq avadanlıq seçilməyib")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("SELECT * FROM studios WHERE id = ?", (req.studio_id,))
        studio = c.fetchone()
        studio_name = studio["name"] if studio else "S1 — Fatimiyyə"

        items_to_ret = []
        for code in codes:
            c.execute("SELECT * FROM items WHERE code = ?", (code,))
            item = c.fetchone()
            if not item:
                raise HTTPException(status_code=404, detail=f"Avadanlıq tapılmadı: {code}")
            if item["current_holder_id"] and item["current_holder_id"] != auth_user["id"] and auth_user.get("role") != "ADMIN":
                raise HTTPException(status_code=403, detail=f"'{item['name']}' başqasının üzərindədir")
            items_to_ret.append(item)

        for item in items_to_ret:
            c.execute("""
                UPDATE items
                SET status = 'available',
                    current_holder_id = NULL,
                    active_kit_id = NULL,
                    active_kit_name = NULL,
                    current_location = ?,
                    last_action_date = ?,
                    last_action_by = ?
                WHERE code = ?
            """, (req.studio_id, now, f"{auth_user['name']} ({studio_name} qaytardı)", item["code"]))

            c.execute("""
                INSERT INTO history (
                    id, action, item_code, item_name, unit_number,
                    user_id, user_name, studio_name, note, timestamp
                ) VALUES (?, 'return', ?, ?, ?, ?, ?, ?, ?, ?)
            """, (
                str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
                auth_user["id"], auth_user["name"], studio_name,
                req.note or f"Toplu qaytarılma ({len(items_to_ret)} ədəd)", now
            ))

        conn.commit()
        return {"success": True, "count": len(items_to_ret), "message": f"{len(items_to_ret)} ədəd avadanlıq {studio_name} məkanına bir dəfəlik təhvil verildi!"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/action/bulk-handover")
def action_bulk_handover(req: BulkHandoverReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində təhvil almaq olmaz")
    codes = [c.strip() for c in (req.item_codes or []) if c and c.strip()]
    if not codes:
        raise HTTPException(status_code=400, detail="Heç bir avadanlıq seçilməyib")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        moved = 0
        for code in codes:
            c.execute("SELECT * FROM items WHERE code = ?", (code,))
            item = c.fetchone()
            if not item:
                continue
            prev_holder_id = item["current_holder_id"]
            if prev_holder_id == auth_user["id"]:
                continue
            from_name = "S1 Anbar"
            if prev_holder_id:
                u = c.execute("SELECT name FROM users WHERE id = ?", (prev_holder_id,)).fetchone()
                if u:
                    from_name = u["name"]

            c.execute("""
                UPDATE items
                SET status = 'in_use',
                    current_holder_id = ?,
                    active_kit_id = NULL,
                    active_kit_name = NULL,
                    last_action_date = ?,
                    last_action_by = ?
                WHERE code = ?
            """, (auth_user["id"], now, f"{auth_user['name']} (Təhvil aldı: {from_name})", item["code"]))

            c.execute("""
                INSERT INTO history (
                    id, action, item_code, item_name, unit_number,
                    from_user_id, from_user_name, to_user_id, to_user_name,
                    note, timestamp
                ) VALUES (?, 'handover', ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """, (
                str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
                prev_holder_id, from_name, auth_user["id"], auth_user["name"],
                req.note or "Toplu təhvil alma", now
            ))
            moved += 1

        conn.commit()
        return {"success": True, "count": moved, "message": f"{moved} ədəd avadanlıq bir dəfəlik adınıza təhvil alındı!"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== DƏST / KIT CHECKOUT (ATOMIC BUNDLE) ====================

@app.post("/api/action/kit/checkout")
def action_kit_checkout(req: KitCheckoutReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində dəst götürmək olmaz")
    if req.user_id and req.user_id != auth_user["id"]:
        raise HTTPException(status_code=403, detail="Başqa istifadəçinin adından dəst götürə bilməzsiniz!")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM kits WHERE id = ?", (req.kit_id,))
        kit = c.fetchone()
        if not kit:
            raise HTTPException(status_code=404, detail="Dəst tapılmadı")
            
        user = auth_user
            
        c.execute("SELECT category, model_name, quantity FROM kit_items WHERE kit_id = ?", (kit["id"],))
        kit_items = c.fetchall()
        
        # 1. ATOMIC VERIFICATION: Check availability for every single item in the kit
        missing_items = []
        selected_units = []
        
        for ki in kit_items:
            cat = ki["category"]
            model = ki["model_name"]
            qty = ki["quantity"]
            
            c.execute("""
                SELECT * FROM items 
                WHERE name = ? AND status = 'available'
                ORDER BY unit_number ASC
                LIMIT ?
            """, (model, qty))
            found_units = c.fetchall()
            
            if len(found_units) < qty:
                missing_items.append({
                    "model": model,
                    "needed": qty,
                    "available": len(found_units)
                })
            else:
                selected_units.extend(found_units)
                
        # 2. If any item is missing, ABORT transaction completely and inform user
        if missing_items:
            missing_text = ", ".join([f"{m['model']} (lazım: {m['needed']}, anbarda: {m['available']})" for m in missing_items])
            conn.rollback()
            return JSONResponse(
                status_code=409,
                content={
                    "success": False,
                    "missing": missing_items,
                    "message": f"Dəst natamamdır! Çatışmayan avadanlıqlar: {missing_text}"
                }
            )
            
        # 3. All items available: perform bulk atomic checkout
        for unit in selected_units:
            c.execute("""
                UPDATE items 
                SET status = 'in_use',
                    current_holder_id = ?,
                    active_kit_id = ?,
                    active_kit_name = ?,
                    last_action_date = ?,
                    last_action_by = ?
                WHERE code = ?
            """, (user["id"], kit["id"], kit["name"], now, f"{user['name']} ({kit['name']})", unit["code"]))
            
            c.execute("""
                INSERT INTO history (
                    id, action, item_code, item_name, unit_number,
                    user_id, user_name, note, timestamp
                ) VALUES (?, 'kit_checkout', ?, ?, ?, ?, ?, ?, ?)
            """, (
                str(uuid.uuid4()), unit["code"], unit["name"], unit["unit_number"],
                user["id"], user["name"], f"Dəst ilə götürüldü: {kit['name']}", now
            ))
            
        conn.commit()
        return {
            "success": True,
            "message": f"'{kit['name']}' üzrə {len(selected_units)} ədəd avadanlıq 1 toxunuşla adınıza keçirildi!",
            "units_count": len(selected_units)
        }
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/action/kit/return")
def action_kit_return(req: KitReturnReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        kit = c.execute("SELECT * FROM kits WHERE id = ?", (req.kit_id,)).fetchone()
        if not kit:
            raise HTTPException(status_code=404, detail="Dəst tapılmadı")

        studio = c.execute("SELECT * FROM studios WHERE id = ?", (req.studio_id,)).fetchone()
        studio_name = studio["name"] if studio else "S1 — Fatimiyyə"

        rows = c.execute("""
            SELECT * FROM items
            WHERE active_kit_id = ? AND current_holder_id = ? AND status = 'in_use'
        """, (req.kit_id, auth_user["id"])).fetchall()

        if not rows and auth_user.get("role") == "ADMIN":
            rows = c.execute("""
                SELECT * FROM items
                WHERE active_kit_id = ? AND status = 'in_use'
            """, (req.kit_id,)).fetchall()

        if not rows:
            # Fallback for items taken as kit before active_kit_id column existed
            rows = c.execute("""
                SELECT * FROM items
                WHERE current_holder_id = ? AND status = 'in_use' AND last_action_by LIKE ?
            """, (auth_user["id"], f"%({kit['name']})%")).fetchall()

        if not rows:
            raise HTTPException(status_code=404, detail="Bu dəst üzrə üzərinizdə aktiv avadanlıq tapılmadı")

        for item in rows:
            c.execute("""
                UPDATE items
                SET status = 'available',
                    current_holder_id = NULL,
                    active_kit_id = NULL,
                    active_kit_name = NULL,
                    current_location = ?,
                    last_action_date = ?,
                    last_action_by = ?
                WHERE code = ?
            """, (req.studio_id, now, f"{auth_user['name']} ({kit['name']} dəsti qaytarıldı)", item["code"]))

            c.execute("""
                INSERT INTO history (
                    id, action, item_code, item_name, unit_number,
                    user_id, user_name, studio_name, note, timestamp
                ) VALUES (?, 'kit_return', ?, ?, ?, ?, ?, ?, ?, ?)
            """, (
                str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
                auth_user["id"], auth_user["name"], studio_name,
                req.note or f"Dəst olaraq qaytarıldı: {kit['name']}", now
            ))

        conn.commit()
        return {
            "success": True,
            "count": len(rows),
            "message": f"'{kit['name']}' dəsti ({len(rows)} ədəd) bir dəfəlik {studio_name} məkanına qaytarıldı!"
        }
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== DAMAGE & RESOLUTION ====================

@app.post("/api/action/report-damage")
async def report_damage(
    item_code: str = Form(...),
    user_id: Optional[str] = Form(None),
    severity: str = Form(...),
    description: str = Form(...),
    photo: Optional[UploadFile] = File(None),
    file: Optional[UploadFile] = File(None),
    auth_user: Dict[str, Any] = Depends(get_authenticated_user)
):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    acting_uid = auth_user["id"]
    user_name = auth_user["name"]
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        upload = photo or file
        photo_url = None
        if upload and upload.filename:
            ext = os.path.splitext(upload.filename)[1] or ".jpg"
            unique_fn = f"dmg_{uuid.uuid4().hex[:10]}{ext}"
            dest_path = os.path.join(UPLOADS_DIR, unique_fn)
            with open(dest_path, "wb") as buffer:
                shutil.copyfileobj(upload.file, buffer)
            photo_url = f"/uploads/{unique_fn}"
            
        holder_name = "Bazada"
        if item["current_holder_id"]:
            c.execute("SELECT name FROM users WHERE id = ?", (item["current_holder_id"],))
            u = c.fetchone()
            if u:
                holder_name = u["name"]
                
        dmg_id = str(uuid.uuid4())
        c.execute("""
            INSERT INTO damages (
                id, item_code, item_name, unit_number,
                reported_by_id, reported_by_name,
                responsible_user_id, responsible_user_name,
                severity, description, photo_url, created_at, resolved
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)
        """, (
            dmg_id, item["code"], item["name"], item["unit_number"],
            acting_uid, user_name, item["current_holder_id"], holder_name,
            severity, description, photo_url, now
        ))
        
        new_cond = "broken" if "sınıq" in severity.lower() else "minor_defect"
        c.execute("UPDATE items SET condition = ? WHERE code = ?", (new_cond, item["code"]))
        
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                user_id, user_name, note, timestamp
            ) VALUES (?, 'damage_report', ?, ?, ?, ?, ?, ?, ?)
        """, (
            str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
            acting_uid, user_name, f"{severity}: {description}", now
        ))
        
        conn.commit()
        return {"success": True, "message": "Zədə aktı rəsmi olaraq qeydə alındı"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/action/resolve-damage")
def action_resolve_damage(req: ResolveDamageReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM damages WHERE id = ?", (req.damage_id,))
        dmg = c.fetchone()
        if not dmg:
            raise HTTPException(status_code=404, detail="Zədə qeydi tapılmadı")
            
        user = auth_user
        user_name = user["name"]
        
        c.execute("""
            UPDATE damages 
            SET resolved = 1,
                resolved_at = ?,
                resolved_by = ?,
                resolve_note = ?
            WHERE id = ?
        """, (now, user_name, req.note or "Təmir olundu və saz vəziyyətə gətirildi", req.damage_id))
        
        # Check if there are other unresolved damages for this item
        c.execute("""
            SELECT COUNT(*) FROM damages 
            WHERE item_code = ? AND resolved = 0 AND id != ?
        """, (dmg["item_code"], req.damage_id))
        unresolved_count = c.fetchone()[0]
        
        if unresolved_count == 0:
            c.execute("""
                UPDATE items 
                SET condition = 'good',
                    status = CASE WHEN status = 'damaged' THEN 'available' ELSE status END
                WHERE code = ?
            """, (dmg["item_code"],))
            
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                user_id, user_name, note, timestamp
            ) VALUES (?, 'damage_resolved', ?, ?, ?, ?, ?, ?, ?)
        """, (
            str(uuid.uuid4()), dmg["item_code"], dmg["item_name"], dmg["unit_number"],
            user["id"] if user else None, user_name, f"Zədə həll edildi: {req.note or 'Təmir olundu'}", now
        ))
        
        conn.commit()
        return {"success": True, "message": f"{dmg['item_name']} üzrə zədə həll edildi kimi qeyd olundu"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/damages/delete/{damage_id}")
def delete_damage_record(damage_id: str, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        row = c.execute("SELECT * FROM damages WHERE id = ?", (damage_id,)).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Qeyd tapılmadı")
        if not row["resolved"]:
            raise HTTPException(status_code=400, detail="Yalnız təmir olunmuş (həll edilmiş) qeydləri tarixçədən silmək olar")
        c.execute("DELETE FROM damages WHERE id = ?", (damage_id,))
        conn.commit()
        return {"success": True, "message": "Təmir qeydi tarixçədən silindi"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/damages/clear-resolved")
def clear_resolved_damages(admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        cnt = c.execute("SELECT COUNT(*) FROM damages WHERE resolved = 1").fetchone()[0]
        c.execute("DELETE FROM damages WHERE resolved = 1")
        conn.commit()
        return {"success": True, "count": cnt, "message": f"{cnt} ədəd təmir olunmuş qeyd tarixçədən təmizləndi"}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== ADMIN: KITS & GEAR MANAGEMENT ====================

@app.post("/api/kits/create")
def admin_create_kit(req: CreateKitReq, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    kit_id = f"kit_{uuid.uuid4().hex[:8]}"
    
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("""
            INSERT INTO kits (id, name, description, icon, created_by, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
        """, (kit_id, req.name, req.description, req.icon or "🎒", admin_user["id"], now))
        
        for item in req.items:
            c.execute("""
                INSERT INTO kit_items (kit_id, category, model_name, quantity)
                VALUES (?, ?, ?, ?)
            """, (kit_id, item.category, item.model_name, item.quantity))
            
        conn.commit()
        return {"success": True, "message": f"'{req.name}' dəsti uğurla yaradıldı", "kit_id": kit_id}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/kits/{kit_id}/add-items")
def kit_add_items(kit_id: str, req: KitAddItemsReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində dəstə əlavə etmək olmaz")
    if not req.items:
        raise HTTPException(status_code=400, detail="Əlavə ediləcək avadanlıq seçilməyib")

    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        kit = c.execute("SELECT * FROM kits WHERE id = ?", (kit_id,)).fetchone()
        if not kit:
            raise HTTPException(status_code=404, detail="Dəst tapılmadı")

        for item in req.items:
            qty = max(1, int(item.quantity or 1))
            existing = c.execute(
                "SELECT id, quantity FROM kit_items WHERE kit_id = ? AND model_name = ?",
                (kit_id, item.model_name)
            ).fetchone()
            if existing:
                c.execute(
                    "UPDATE kit_items SET quantity = quantity + ? WHERE id = ?",
                    (qty, existing["id"])
                )
            else:
                c.execute(
                    "INSERT INTO kit_items (kit_id, category, model_name, quantity) VALUES (?, ?, ?, ?)",
                    (kit_id, item.category, item.model_name, qty)
                )
        conn.commit()
        return {"success": True, "message": f"Avadanlıqlar '{kit['name']}' dəstinə əlavə edildi!"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/kits/{kit_id}/remove-item")
def kit_remove_item(kit_id: str, req: KitRemoveItemReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    if auth_user.get("role") == "VIEWER":
        raise HTTPException(status_code=403, detail="Viewer rejimində dəstdən silmək olmaz")
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("DELETE FROM kit_items WHERE kit_id = ? AND model_name = ?", (kit_id, req.model_name))
        conn.commit()
        return {"success": True, "message": f"'{req.model_name}' dəstdən çıxarıldı"}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/kits/delete/{kit_id}")
def admin_delete_kit(kit_id: str, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("DELETE FROM kits WHERE id = ?", (kit_id,))
        c.execute("DELETE FROM kit_items WHERE kit_id = ?", (kit_id,))
        conn.commit()
        return {"success": True, "message": "Dəst silindi"}
    finally:
        conn.close()

@app.post("/api/items/create")
def admin_create_items(req: CreateItemReq, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    created_codes = []
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        # Determine starting index cleanly without colliding after deletions
        c.execute("SELECT COALESCE(MAX(unit_number), 0) FROM items WHERE category = ? AND name = ?", (req.category, req.name))
        max_unit = c.fetchone()[0] or 0
        
        unit_num = max_unit
        for _ in range(req.count):
            unit_num += 1
            item_code = f"{req.code_prefix}-{unit_num:02d}"
            while c.execute("SELECT 1 FROM items WHERE code = ?", (item_code,)).fetchone():
                unit_num += 1
                item_code = f"{req.code_prefix}-{unit_num:02d}"
            item_id = f"item_{uuid.uuid4().hex[:8]}"
            
            c.execute("""
                INSERT INTO items (
                    id, code, category, name, unit_number, total_units,
                    home_location, current_location, is_stationary, current_holder_id,
                    status, condition, note, last_action_date, last_action_by
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, 'available', 'good', ?, ?, 'Admin')
            """, (
                item_id, item_code, req.category, req.name, unit_num, unit_num,
                req.home_location, req.home_location, 1 if req.is_stationary else 0,
                req.note or "", now
            ))
            created_codes.append(item_code)
            
        conn.commit()
        return {"success": True, "message": f"{req.count} ədəd '{req.name}' bazaya əlavə edildi", "codes": created_codes}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/items/status")
def admin_update_item_status(req: UpdateItemStatusReq, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("SELECT * FROM items WHERE code = ?", (req.item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        holder = None if req.status in ["available", "maintenance", "retired"] else item["current_holder_id"]
        
        c.execute("""
            UPDATE items 
            SET status = ?,
                condition = ?,
                current_holder_id = ?,
                last_action_date = ?,
                last_action_by = 'Admin'
            WHERE code = ?
        """, (req.status, req.condition or item["condition"], holder, now, req.item_code))
        
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                user_name, note, timestamp
            ) VALUES (?, 'status_change', ?, ?, ?, 'Admin', ?, ?)
        """, (
            str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
            f"Status dəyişdirildi: {req.status} ({req.note or ''})", now
        ))
        
        conn.commit()
        return {"success": True, "message": f"{item['name']} statusu yeniləndi: {req.status}"}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/items/delete/{item_code}")
def admin_delete_item(item_code: str, user_id: Optional[str] = None, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("SELECT * FROM items WHERE code = ? OR id = ?", (item_code, item_code))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
        
        user_name = admin_user["name"]

        # Clean from damages if any
        c.execute("DELETE FROM damages WHERE item_code = ?", (item["code"],))

        # Log to history
        c.execute("""
            INSERT INTO history (
                id, action, item_code, item_name, unit_number,
                user_name, note, timestamp
            ) VALUES (?, 'delete_item', ?, ?, ?, ?, 'Avadanlıq bazadan silindi', ?)
        """, (
            str(uuid.uuid4()), item["code"], item["name"], item["unit_number"],
            user_name, now
        ))

        # Delete the item
        c.execute("DELETE FROM items WHERE id = ?", (item["id"],))

        # Only clean from kit_items if no units of this model remain in inventory
        c.execute("SELECT COUNT(*) FROM items WHERE category = ? AND name = ?", (item["category"], item["name"]))
        remaining = c.fetchone()[0]
        if remaining == 0:
            c.execute("DELETE FROM kit_items WHERE category = ? AND model_name = ?", (item["category"], item["name"]))
        conn.commit()
        return {"success": True, "message": f"'{item['name']}' ({item['code']}) bazadan tamamilə silindi"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.get("/api/admin/item-history/{item_code}")
def admin_get_item_history(item_code: str, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("""
            SELECT * FROM history
            WHERE item_code = ?
            ORDER BY timestamp DESC
            LIMIT 100
        """, (item_code,))
        rows = [dict(r) for r in c.fetchall()]
        return {"success": True, "item_code": item_code, "history": rows}
    finally:
        conn.close()

@app.post("/api/history/delete/{history_id}")
def admin_delete_history_entry(history_id: str, admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("DELETE FROM history WHERE id = ?", (history_id,))
        conn.commit()
        return {"success": True, "message": "Tarixçə qeydi silindi"}
    finally:
        conn.close()

@app.post("/api/history/clear-damage-logs")
def admin_clear_damage_history_logs(admin_user: Dict[str, Any] = Depends(require_admin_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("DELETE FROM history WHERE action IN ('damage_report', 'damage_resolved')")
        conn.commit()
        return {"success": True, "message": "Təmir / zədə tarixçə qeydləri təmizləndi"}
    finally:
        conn.close()

@app.post("/api/users/update")
def update_users(req: UpdateUsersReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    is_admin = auth_user.get("role") == "ADMIN"

    for u in req.users:
        if not is_admin:
            if u.get("id") != auth_user["id"]:
                raise HTTPException(status_code=403, detail="Başqa əməkdaşın profilini yalnız Admin dəyişə bilər!")
            if (u.get("role") or "").upper() == "ADMIN":
                raise HTTPException(status_code=403, detail="ADMIN rolunu yalnız mövcud Admin təyin edə bilər!")

    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        for u in req.users:
            new_role = u.get("role")
            if not is_admin and new_role == "ADMIN":
                new_role = auth_user["role"]
            c.execute("""
                UPDATE users 
                SET name = ?,
                    role = COALESCE(?, role),
                    phone = COALESCE(?, phone),
                    avatar = COALESCE(?, avatar)
                WHERE id = ?
            """, (u["name"], new_role, u.get("phone"), u.get("avatar"), u["id"]))
        admin_cnt = c.execute("SELECT COUNT(*) FROM users WHERE role = 'ADMIN'").fetchone()[0]
        if admin_cnt < 1:
            conn.rollback()
            raise HTTPException(status_code=400, detail="Sistemdə ən azı 1 nəfər ADMIN qalmalıdır! Adminlikdən çıxanda yerinizə başqa bir əməkdaşı ADMIN seçin.")
        conn.commit()
        checkpoint_wal(conn)
        return {"success": True, "message": "İstifadəçi məlumatları yeniləndi"}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/upload-photo")
async def upload_photo(
    file: Optional[UploadFile] = File(None),
    photo: Optional[UploadFile] = File(None),
    auth_user: Dict[str, Any] = Depends(get_authenticated_user)
):
    upload = file or photo
    if not upload:
        raise HTTPException(status_code=400, detail="Şəkil faylı seçilməyib")
    ext = os.path.splitext(upload.filename or "")[1].lower() or ".jpg"
    if ext not in [".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic"]:
        ext = ".jpg"
    unique_fn = f"photo_{uuid.uuid4().hex[:10]}{ext}"
    dest_path = os.path.join(UPLOADS_DIR, unique_fn)
    with open(dest_path, "wb") as buffer:
        shutil.copyfileobj(upload.file, buffer)
    return {"url": f"/uploads/{unique_fn}"}

@app.post("/api/upload-media")
async def upload_chat_media(
    file: UploadFile = File(...),
    kind_hint: Optional[str] = Form(None),
    auth_user: Dict[str, Any] = Depends(get_authenticated_user)
):
    orig_name = os.path.basename(file.filename or "fayl")
    ext = os.path.splitext(orig_name)[1].lower()
    blocked_exts = {".exe", ".bat", ".cmd", ".ps1", ".vbs", ".sh", ".msi", ".dll", ".html", ".htm", ".svg", ".js"}
    if ext in blocked_exts:
        raise HTTPException(status_code=400, detail="Bu fayl növünə təhlükəsizlik səbəbilə icazə verilmir")

    image_exts = {".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic"}
    voice_exts = {".webm", ".ogg", ".oga", ".mp3", ".m4a", ".wav", ".aac", ".opus"}
    video_exts = {".mp4", ".mov", ".m4v", ".mkv", ".avi"}

    content_type = (file.content_type or "").lower()
    if kind_hint in ("voice", "video", "image", "file"):
        media_type = kind_hint
    elif ext in image_exts or content_type.startswith("image/"):
        media_type = "image"
    elif ext in video_exts or content_type.startswith("video/"):
        media_type = "video"
    elif ext in voice_exts or content_type.startswith("audio/"):
        media_type = "voice"
    else:
        media_type = "file"

    if not ext:
        ext = {"image": ".jpg", "voice": ".webm", "video": ".mp4", "file": ".bin"}[media_type]

    data = await file.read()
    max_bytes = 35 * 1024 * 1024
    if len(data) > max_bytes:
        raise HTTPException(status_code=413, detail="Fayl ölçüsü 35 MB-dan böyük ola bilməz")

    unique_fn = f"chat_{media_type}_{uuid.uuid4().hex[:10]}{ext}"
    dest_path = os.path.join(UPLOADS_DIR, unique_fn)
    with open(dest_path, "wb") as f:
        f.write(data)

    return {
        "success": True,
        "url": f"/uploads/{unique_fn}",
        "media_type": media_type,
        "file_name": orig_name,
        "file_size": len(data)
    }

@app.post("/api/backup/restore")
async def import_backup(file: UploadFile = File(...), admin_user: Dict[str, Any] = Depends(require_admin_user)):
    raw = await file.read()
    if len(raw) < 100 or not raw.startswith(b"SQLite format 3\x00"):
        raise HTTPException(status_code=400, detail="Etibarlı SQLite (.db) backup faylı deyil")
    tmp_restore = DB_PATH + ".restore_tmp"
    with open(tmp_restore, "wb") as f:
        f.write(raw)
    try:
        test_conn = sqlite3.connect(tmp_restore)
        u_cnt = test_conn.execute("SELECT COUNT(*) FROM users").fetchone()[0]
        test_conn.close()
        if u_cnt <= 0:
            raise HTTPException(status_code=400, detail="Backup faylında istifadəçi cədvəli boşdur")
        shutil.move(tmp_restore, DB_PATH)
        for suf in ("-wal", "-shm"):
            if os.path.exists(DB_PATH + suf):
                try:
                    os.remove(DB_PATH + suf)
                except Exception:
                    pass
        init_migrations()
        return {"success": True, "message": f"Baza nüsxəsi bərpa edildi ({u_cnt} istifadəçi)!"}
    except HTTPException:
        if os.path.exists(tmp_restore):
            os.remove(tmp_restore)
        raise
    except Exception as e:
        if os.path.exists(tmp_restore):
            os.remove(tmp_restore)
        raise HTTPException(status_code=400, detail=f"Bərpa xətası: {e}")

@app.get("/api/backup")
def export_backup(token: Optional[str] = None, x_auth_token: Optional[str] = Header(None)):
    user = resolve_session_user(x_auth_token or token)
    if not user or user.get("role") != "ADMIN":
        raise HTTPException(status_code=403, detail="Baza nüsxəsini yalnız Admin yükləyə bilər")
    if os.path.exists(DB_PATH):
        conn = get_db()
        try:
            conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        finally:
            conn.close()
        return FileResponse(DB_PATH, filename="tech_control_backup.db")
    raise HTTPException(status_code=404, detail="Baza tapılmadı")

# ==================== TEAM & DIRECT CHAT ====================

def _normalize_chat_channel(channel: str, user_id: str) -> str:
    ch = (channel or "general").strip()
    if ch == "general":
        return "general"
    if ch.startswith("dm:"):
        parts = ch.split(":")
        if len(parts) == 3 and parts[1] and parts[2] and parts[1] != parts[2]:
            if user_id not in (parts[1], parts[2]):
                raise HTTPException(status_code=403, detail="Başqa şəxsi söhbətə giriş icazəniz yoxdur")
            pair = sorted([parts[1], parts[2]])
            return f"dm:{pair[0]}:{pair[1]}"
    raise HTTPException(status_code=400, detail="Yanlış çat kanalı")

@app.get("/api/chat")
def get_chat_messages(channel: str = "general", limit: int = 80, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    norm_ch = _normalize_chat_channel(channel, auth_user["id"])
    safe_limit = max(1, min(int(limit or 80), 200))
    conn = get_db()
    c = conn.cursor()
    try:
        rows = c.execute("""
            SELECT * FROM (
                SELECT * FROM chat_messages
                WHERE channel = ?
                ORDER BY created_at DESC
                LIMIT ?
            ) ORDER BY created_at ASC
        """, (norm_ch, safe_limit)).fetchall()

        uid = auth_user["id"]
        chan_rows = c.execute("""
            SELECT channel, COUNT(*) AS cnt, MAX(created_at) AS last_at, MAX(id) AS last_id
            FROM chat_messages
            WHERE channel = 'general' OR channel LIKE ? OR channel LIKE ?
            GROUP BY channel
        """, (f"dm:{uid}:%", f"dm:%:{uid}")).fetchall()

        return {
            "success": True,
            "channel": norm_ch,
            "messages": [dict(r) for r in rows],
            "channels_meta": {r["channel"]: {"count": r["cnt"], "last_at": r["last_at"], "last_id": r["last_id"]} for r in chan_rows}
        }
    finally:
        conn.close()

@app.post("/api/chat/send")
def send_chat_message(req: SendChatReq, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    norm_ch = _normalize_chat_channel(req.channel, auth_user["id"])
    text = (req.message or "").strip()
    photo_url = (req.photo_url or "").strip() or None
    media_type = (req.media_type or "").strip() or ("image" if photo_url else None)
    media_url = (req.media_url or "").strip() or photo_url
    file_name = (req.file_name or "").strip() or None
    file_size = int(req.file_size or 0)
    duration_sec = int(req.duration_sec or 0)
    item_code = (req.item_code or "").strip() or None
    item_name = (req.item_name or "").strip() or None

    if not text and not media_url and not item_code:
        raise HTTPException(status_code=400, detail="Boş mesaj göndərmək olmaz")
    if len(text) > 1500:
        raise HTTPException(status_code=400, detail="Mesaj çox uzundur (maksimum 1500 simvol)")

    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    msg_id = f"msg_{uuid.uuid4().hex[:12]}"
    try:
        c.execute("BEGIN IMMEDIATE")
        if item_code and not item_name:
            row = c.execute("SELECT name, unit_number FROM items WHERE code = ?", (item_code,)).fetchone()
            if row:
                item_name = f"{row['name']} #{row['unit_number']:02d}"
        c.execute("""
            INSERT INTO chat_messages (
                id, channel, sender_id, sender_name, sender_role, sender_avatar,
                message, photo_url, item_code, item_name,
                media_type, media_url, file_name, file_size, duration_sec, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """, (
            msg_id, norm_ch, auth_user["id"], auth_user["name"],
            auth_user.get("role") or "OPERATOR", auth_user.get("avatar") or "👤",
            text, photo_url, item_code, item_name,
            media_type, media_url, file_name, file_size, duration_sec, now
        ))
        conn.commit()
        created = {
            "id": msg_id,
            "channel": norm_ch,
            "sender_id": auth_user["id"],
            "sender_name": auth_user["name"],
            "sender_role": auth_user.get("role") or "OPERATOR",
            "sender_avatar": auth_user.get("avatar") or "👤",
            "message": text,
            "photo_url": photo_url,
            "item_code": item_code,
            "item_name": item_name,
            "media_type": media_type,
            "media_url": media_url,
            "file_name": file_name,
            "file_size": file_size,
            "duration_sec": duration_sec,
            "created_at": now
        }
        return {"success": True, "message_obj": created}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/chat/delete/{msg_id}")
def delete_chat_message(msg_id: str, auth_user: Dict[str, Any] = Depends(get_authenticated_user)):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        row = c.execute("SELECT * FROM chat_messages WHERE id = ?", (msg_id,)).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Mesaj tapılmadı")
        if row["sender_id"] != auth_user["id"] and auth_user.get("role") != "ADMIN":
            raise HTTPException(status_code=403, detail="Yalnız öz mesajınızı və ya Admin mesajları silə bilər")
        c.execute("DELETE FROM chat_messages WHERE id = ?", (msg_id,))
        conn.commit()
        return {"success": True, "deleted_id": msg_id}
    except HTTPException:
        conn.rollback()
        raise
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

# ==================== APK DOWNLOAD & INSTALL PAGE ====================

@app.get("/sw.js")
def serve_sw():
    response = FileResponse(os.path.join(STATIC_DIR, "sw.js"), media_type="application/javascript")
    response.headers["Cache-Control"] = "no-cache, no-store, must-revalidate"
    response.headers["Service-Worker-Allowed"] = "/"
    return response

@app.get("/download")
def download_page():
    response = FileResponse(os.path.join(STATIC_DIR, "download.html"))
    response.headers["Cache-Control"] = "no-cache, no-store, must-revalidate"
    return response

@app.get("/api/apk/techcontrol.apk")
def get_apk_file():
    if os.path.exists(APK_PATH):
        response = FileResponse(
            APK_PATH, 
            filename="TechControl-v18.1.apk",
            media_type="application/vnd.android.package-archive"
        )
        response.headers["Cache-Control"] = "no-cache, no-store, must-revalidate"
        return response
    raise HTTPException(status_code=404, detail="APK faylı hazırda generasiya olunur")

# Persist state snapshot to external DB after mutating API calls & prevent API/asset caching
@app.middleware("http")
async def add_static_no_cache(request: Request, call_next):
    response = await call_next(request)
    path = request.url.path
    if path.startswith("/api/"):
        response.headers["Cache-Control"] = "no-store, no-cache, must-revalidate"
        response.headers["Pragma"] = "no-cache"
        response.headers["Expires"] = "0"
    elif path.startswith("/static/") and (path.endswith(".css") or path.endswith(".js")):
        response.headers["Cache-Control"] = "no-cache, no-store, must-revalidate"
    if DATABASE_URL and path.startswith("/api/") and request.method in ("POST", "PUT", "PATCH", "DELETE") and response.status_code < 400:
        if path.startswith("/api/auth/") or path.startswith("/api/users/") or path == "/api/backup/restore":
            sync_db_to_cloud()
        else:
            threading.Thread(target=sync_db_to_cloud, daemon=True).start()
    return response

app.mount("/uploads", StaticFiles(directory=UPLOADS_DIR), name="uploads")
app.mount("/static", StaticFiles(directory=STATIC_DIR), name="static")

@app.get("/")
def serve_root():
    response = FileResponse(os.path.join(STATIC_DIR, "index.html"))
    response.headers["Cache-Control"] = "no-cache, no-store, must-revalidate"
    response.headers["Pragma"] = "no-cache"
    response.headers["Expires"] = "0"
    return response

if __name__ == "__main__":
    import uvicorn
    print("Tech Control backend başladılır: http://0.0.0.0:8000")
    uvicorn.run(app, host="0.0.0.0", port=8000)
