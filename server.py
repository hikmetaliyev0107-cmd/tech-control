"""
Tech Control - Production Backend Server (FastAPI + SQLite + Atomic Transactions)
Designed for multi-user equipment management, kit bundles, peer-to-peer handover, and audit logging.
"""

import os
import sqlite3
import json
import uuid
import shutil
from datetime import datetime
from typing import Optional, List, Dict, Any
from fastapi import FastAPI, HTTPException, UploadFile, File, Form, Depends, Request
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
    return {"status": "ok", "app": "Tech Control"}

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
    conn.execute("PRAGMA journal_mode = WAL;")
    conn.execute("PRAGMA synchronous = NORMAL;")
    return conn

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
    studio_id: str = "baza"
    condition_status: Optional[str] = "good"
    damage_note: Optional[str] = ""
    damage_photo_url: Optional[str] = None

class KitCheckoutReq(BaseModel):
    kit_id: str
    user_id: str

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

class CreateItemReq(BaseModel):
    name: str
    category: str
    code_prefix: str
    count: int = 1
    home_location: str = "baza"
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

# ==================== CORE STATE API ====================

@app.get("/api/state")
def get_state():
    conn = get_db()
    c = conn.cursor()
    
    # Studios
    c.execute("SELECT * FROM studios ORDER BY id")
    studios = [dict(row) for row in c.fetchall()]
    
    # Users
    c.execute("SELECT * FROM users ORDER BY id")
    users = [dict(row) for row in c.fetchall()]
    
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
        
    # History (Latest 100)
    c.execute("SELECT * FROM history ORDER BY timestamp DESC LIMIT 100")
    history = [dict(row) for row in c.fetchall()]
    
    # Calculated stats
    total_items = len(items)
    in_use_count = sum(1 for i in items if i["status"] == "in_use")
    available_count = sum(1 for i in items if i["status"] == "available")
    damaged_count = sum(1 for d in damages if not d["resolved"])
    
    conn.close()
    
    return {
        "studios": studios,
        "users": users,
        "items": items,
        "kits": kits,
        "damages": damages,
        "history": history,
        "stats": {
            "total": total_items,
            "in_use": in_use_count,
            "available": available_count,
            "damaged": damaged_count
        }
    }

# ==================== ONE-TOUCH CHECKOUT ====================

@app.post("/api/action/checkout")
def action_checkout(req: CheckoutReq):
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
            
        c.execute("SELECT * FROM users WHERE id = ?", (req.user_id,))
        user = c.fetchone()
        if not user:
            raise HTTPException(status_code=404, detail="İstifadəçi tapılmadı")
            
        c.execute("""
            UPDATE items 
            SET status = 'in_use',
                current_holder_id = ?,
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
def action_handover(req: HandoverReq):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (req.item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        c.execute("SELECT * FROM users WHERE id = ?", (req.to_user_id,))
        to_user = c.fetchone()
        if not to_user:
            raise HTTPException(status_code=404, detail="Qəbul edən şəxs tapılmadı")
            
        prev_holder_id = item["current_holder_id"]
        from_name = "Baza"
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
def action_return(req: ReturnReq):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (req.item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        c.execute("SELECT * FROM users WHERE id = ?", (req.user_id,))
        user = c.fetchone()
        user_name = user["name"] if user else "İstifadəçi"
        
        c.execute("SELECT * FROM studios WHERE id = ?", (req.studio_id,))
        studio = c.fetchone()
        studio_name = studio["name"] if studio else "Əsas Baza"
        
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

# ==================== DƏST / KIT CHECKOUT (ATOMIC BUNDLE) ====================

@app.post("/api/action/kit/checkout")
def action_kit_checkout(req: KitCheckoutReq):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM kits WHERE id = ?", (req.kit_id,))
        kit = c.fetchone()
        if not kit:
            raise HTTPException(status_code=404, detail="Dəst tapılmadı")
            
        c.execute("SELECT * FROM users WHERE id = ?", (req.user_id,))
        user = c.fetchone()
        if not user:
            raise HTTPException(status_code=404, detail="İstifadəçi tapılmadı")
            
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
                    last_action_date = ?,
                    last_action_by = ?
                WHERE code = ?
            """, (user["id"], now, f"{user['name']} ({kit['name']})", unit["code"]))
            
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

# ==================== DAMAGE & RESOLUTION ====================

@app.post("/api/action/report-damage")
async def report_damage(
    item_code: str = Form(...),
    user_id: str = Form(...),
    severity: str = Form(...),
    description: str = Form(...),
    photo: Optional[UploadFile] = File(None)
):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM items WHERE code = ?", (item_code,))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
            
        c.execute("SELECT * FROM users WHERE id = ?", (user_id,))
        user = c.fetchone()
        user_name = user["name"] if user else "Naməlum"
        
        photo_url = None
        if photo and photo.filename:
            ext = os.path.splitext(photo.filename)[1] or ".jpg"
            unique_fn = f"dmg_{uuid.uuid4().hex[:10]}{ext}"
            dest_path = os.path.join(UPLOADS_DIR, unique_fn)
            with open(dest_path, "wb") as buffer:
                shutil.copyfileobj(photo.file, buffer)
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
            user_id, user_name, item["current_holder_id"], holder_name,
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
            user_id, user_name, f"{severity}: {description}", now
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
def action_resolve_damage(req: ResolveDamageReq):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    
    try:
        c.execute("BEGIN IMMEDIATE")
        
        c.execute("SELECT * FROM damages WHERE id = ?", (req.damage_id,))
        dmg = c.fetchone()
        if not dmg:
            raise HTTPException(status_code=404, detail="Zədə qeydi tapılmadı")
            
        c.execute("SELECT * FROM users WHERE id = ?", (req.user_id,))
        user = c.fetchone()
        user_name = user["name"] if user else "İstifadəçi"
        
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

# ==================== ADMIN: KITS & GEAR MANAGEMENT ====================

@app.post("/api/kits/create")
def admin_create_kit(req: CreateKitReq):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    kit_id = f"kit_{uuid.uuid4().hex[:8]}"
    
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("""
            INSERT INTO kits (id, name, description, icon, created_by, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
        """, (kit_id, req.name, req.description, req.icon or "🎒", req.user_id, now))
        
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

@app.post("/api/kits/delete/{kit_id}")
def admin_delete_kit(kit_id: str):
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
def admin_create_items(req: CreateItemReq):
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
def admin_update_item_status(req: UpdateItemStatusReq):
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
def admin_delete_item(item_code: str, user_id: Optional[str] = None):
    conn = get_db()
    c = conn.cursor()
    now = datetime.now().isoformat()
    try:
        c.execute("BEGIN IMMEDIATE")
        c.execute("SELECT * FROM items WHERE code = ? OR id = ?", (item_code, item_code))
        item = c.fetchone()
        if not item:
            raise HTTPException(status_code=404, detail="Avadanlıq tapılmadı")
        
        user_name = "Admin"
        if user_id:
            c.execute("SELECT name FROM users WHERE id = ?", (user_id,))
            u = c.fetchone()
            if u:
                user_name = u["name"]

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

@app.post("/api/users/update")
def update_users(req: UpdateUsersReq):
    conn = get_db()
    c = conn.cursor()
    try:
        c.execute("BEGIN IMMEDIATE")
        for u in req.users:
            c.execute("""
                UPDATE users 
                SET name = ?,
                    role = COALESCE(?, role),
                    phone = COALESCE(?, phone),
                    avatar = COALESCE(?, avatar)
                WHERE id = ?
            """, (u["name"], u.get("role"), u.get("phone"), u.get("avatar"), u["id"]))
        conn.commit()
        return {"success": True, "message": "İstifadəçi məlumatları yeniləndi"}
    except Exception as e:
        conn.rollback()
        raise HTTPException(status_code=500, detail=str(e))
    finally:
        conn.close()

@app.post("/api/upload-photo")
async def upload_photo(file: UploadFile = File(...)):
    ext = os.path.splitext(file.filename)[1] or ".jpg"
    unique_fn = f"photo_{uuid.uuid4().hex[:10]}{ext}"
    dest_path = os.path.join(UPLOADS_DIR, unique_fn)
    with open(dest_path, "wb") as buffer:
        shutil.copyfileobj(file.file, buffer)
    return {"url": f"/uploads/{unique_fn}"}

@app.get("/api/backup")
def export_backup():
    if os.path.exists(DB_PATH):
        return FileResponse(DB_PATH, filename="tech_control_backup.db")
    raise HTTPException(status_code=404, detail="Baza tapılmadı")

# ==================== APK DOWNLOAD & INSTALL PAGE ====================

@app.get("/download")
def download_page():
    return FileResponse(os.path.join(STATIC_DIR, "download.html"))

@app.get("/api/apk/techcontrol.apk")
def get_apk_file():
    if os.path.exists(APK_PATH):
        return FileResponse(
            APK_PATH, 
            filename="TechControl.apk",
            media_type="application/vnd.android.package-archive"
        )
    raise HTTPException(status_code=404, detail="APK faylı hazırda generasiya olunur")

# Static files mounts with no-cache headers for instant updates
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
