"""
Inventory and Studio database parser & generator for Media Gear Tracker.
"""

import json
import csv
import os

STUDIOS = [
    {
        "id": "baza",
        "code": "BAZA",
        "name": "Əsas Baza (Mərkəzi Anbar)",
        "description": "Avadanlıqların ümumi saxlanıldığı əsas yer"
    },
    {
        "id": "s1",
        "code": "S1",
        "name": "S1 — Fatimiyyə",
        "description": "Fatimiyyə studiyası (havadakı tavan işıqları və stasionar avadanlıqlar)"
    },
    {
        "id": "s2",
        "code": "S2",
        "name": "S2 — SMM",
        "description": "SMM studiyası (4 ədəd daimi kamera ştativi və stasionar işıqlar)"
    },
    {
        "id": "s3",
        "code": "S3",
        "name": "S3 — Suraxanı",
        "description": "Suraxanı studiyası"
    },
    {
        "id": "s4",
        "code": "S4",
        "name": "S4 — Məllimlər otağı",
        "description": "Müəllimlər otağı studiyası"
    },
    {
        "id": "s5",
        "code": "S5",
        "name": "S5 — Xalid əmi gil",
        "description": "Xalid əmi gil studiyası"
    }
]

# Initial 9 team members (can be updated or added in settings)
DEFAULT_USERS = [
    {"id": "u1", "name": "Admin / Rəhbər", "role": "admin", "phone": ""},
    {"id": "u2", "name": "Operator 1", "role": "operator", "phone": ""},
    {"id": "u3", "name": "Operator 2", "role": "operator", "phone": ""},
    {"id": "u4", "name": "Operator 3", "role": "operator", "phone": ""},
    {"id": "u5", "name": "Operator 4", "role": "operator", "phone": ""},
    {"id": "u6", "name": "İşıqçı / Texnik 1", "role": "technician", "phone": ""},
    {"id": "u7", "name": "İşıqçı / Texnik 2", "role": "technician", "phone": ""},
    {"id": "u8", "name": "Səs rejissoru / Texnik", "role": "technician", "phone": ""},
    {"id": "u9", "name": "Mobil / SMM Operator", "role": "operator", "phone": ""}
]

RAW_INVENTORY = [
    (1, "Kameralar", "Sony FS7", 1, "", "CAM-FS7"),
    (2, "Kameralar", "Sony FX6", 2, "", "CAM-FX6"),
    (3, "Kameralar", "Sony FX3", 5, "", "CAM-FX3"),
    (4, "Obyektivlər", "70–200 mm obyektiv", 5, "", "LENS-70-200"),
    (5, "Obyektivlər", "24–70 mm obyektiv", 2, "", "LENS-24-70"),
    (6, "Obyektivlər", "50 mm obyektiv", 1, "", "LENS-50"),
    (7, "Stabilizatorlar", "DJI Ronin RS 2", 1, "", "GIMBAL-RS2"),
    (8, "Ştativ və dayaqlar", "Kamera ştativi", 9, "4 ədədi S2 (SMM) studiyasında daimi qalır", "TRIPOD-CAM"),
    (9, "Ştativ və dayaqlar", "İşıq ştativi", 14, "", "TRIPOD-LIGHT"),
    (10, "Ştativ və dayaqlar", "Tripod", 1, "Kamera ştativlərindən ayrıca", "TRIPOD-SPEC"),
    (11, "Ştativ və dayaqlar", "Juravl (Crane)", 5, "", "CRANE-JUR"),
    (12, "Ştativ və dayaqlar", "Təkər", 3, "", "WHEELS"),
    (13, "Simsiz ötürücülər", "Hollyland ötürücü", 2, "", "WIRELESS-HL"),
    (14, "Batareya və adapterlər", "FX6 böyük batareya", 4, "", "BAT-FX6-L"),
    (15, "Batareya və adapterlər", "FX6 balaca batareya", 5, "", "BAT-FX6-S"),
    (16, "Batareya və adapterlər", "FX6 adapter", 3, "", "ADP-FX6"),
    (17, "Batareya və adapterlər", "FX3 batareya", 11, "", "BAT-FX3"),
    (18, "Batareya və adapterlər", "FX3 adapter", 5, "", "ADP-FX3"),
    (19, "İşıqlar", "Litemons 300 Bi", 4, "", "LIGHT-LM300-BI"),
    (20, "İşıqlar", "Litemons 300 R", 2, "", "LIGHT-LM300-R"),
    (21, "İşıqlar", "ML 60", 4, "", "LIGHT-ML60"),
    (22, "İşıqlar", "ML 100", 2, "", "LIGHT-ML100"),
    (23, "İşıqlar", "ML 60 Bi", 2, "", "LIGHT-ML60-BI"),
    (24, "İşıqlar", "Fresnel", 2, "", "LIGHT-FRESNEL"),
    (25, "İşıqlar", "Godox böyük tub", 1, "", "LIGHT-GODOX-TUB-L"),
    (26, "İşıqlar", "Balaca tub", 1, "", "LIGHT-TUB-S"),
    (27, "İşıqlar", "Nanlite böyük tub", 1, "", "LIGHT-NANLITE-TUB-L"),
    (28, "İşıqlar", "Nanlite balaca tub", 1, "", "LIGHT-NANLITE-TUB-S"),
    (29, "İşıqlar", "RGB 500 R", 2, "", "LIGHT-RGB500-R"),
    (30, "İşıqlar", "FS 400", 1, "", "LIGHT-FS400"),
    (31, "İşıqlar", "FS 600", 1, "", "LIGHT-FS600"),
    (32, "İşıqlar", "M600", 2, "", "LIGHT-M600"),
    (33, "İşıqlar", "1200 Bi K 3", 3, "", "LIGHT-1200BI"),
    (34, "İşıqlar", "Litemons 150D", 1, "", "LIGHT-LM150D"),
    (35, "Softbox və modifikatorlar", "Böyük yumru softbox (gridli)", 1, "", "MOD-SB-ROUND-L"),
    (36, "Softbox və modifikatorlar", "Kvadrat softbox (gridli)", 2, "", "MOD-SB-SQ-GR"),
    (37, "Softbox və modifikatorlar", "Yumru softbox (gridli)", 2, "", "MOD-SB-RD-GR"),
    (38, "Softbox və modifikatorlar", "Böyük kvadrat softbox (gridsiz)", 1, "", "MOD-SB-SQ-NOGR"),
    (39, "Softbox və modifikatorlar", "Airbox", 2, "", "MOD-AIRBOX"),
    (40, "Softbox və modifikatorlar", "ML böyük yumru softbox", 2, "", "MOD-ML-SB-L"),
    (41, "Softbox və modifikatorlar", "ML balaca yumru softbox", 2, "", "MOD-ML-SB-S"),
    (42, "Softbox və modifikatorlar", "ML Impact", 4, "", "MOD-ML-IMPACT"),
    (43, "Softbox və modifikatorlar", "SL Impact", 7, "", "MOD-SL-IMPACT"),
    (44, "Softbox və modifikatorlar", "Gobo", 2, "", "MOD-GOBO"),
    (45, "Softbox və modifikatorlar", "Barndoor", 8, "", "MOD-BARNDOOR"),
    (46, "Filtr və aksesuarlar", "ND filter (ML/SL)", 19, "", "ACC-ND-FILTER"),
    (47, "Filtr və aksesuarlar", "Setka", 6, "", "ACC-SETKA"),
    (48, "Filtr və aksesuarlar", "Atrajatel", 3, "", "ACC-REFLECTOR")
]

def generate_inventory():
    items = []
    item_counter = 1

    for row in RAW_INVENTORY:
        num, category, name, count, note, code_prefix = row
        
        for i in range(1, count + 1):
            unique_code = f"{code_prefix}-{i:02d}" if count > 1 else f"{code_prefix}-01"
            item_id = f"item_{item_counter:03d}"
            item_counter += 1
            
            # Default location and stationary logic:
            # 1. 4 Kamera ştativi S2-də qalır
            if code_prefix == "TRIPOD-CAM" and i <= 4:
                home_location = "s2"
                is_stationary = True
                status_note = "S2 (SMM) studiyasında daimi ştativ"
            else:
                home_location = "baza"
                is_stationary = False
                status_note = note

            items.append({
                "id": item_id,
                "code": unique_code,
                "category": category,
                "name": name,
                "unit_number": i,
                "total_units": count,
                "home_location": home_location,
                "current_location": home_location,
                "is_stationary": is_stationary,
                "current_holder_id": None,     # None means it is at its current_location
                "status": "available",          # available, in_use, maintenance, damaged
                "condition": "good",            # good, scratched, minor_defect, broken
                "note": status_note,
                "last_action_date": "2026-11-24T18:00:00",
                "last_action_by": "Sistem Qeydiyyatı",
                "photo_url": None
            })

    return items

if __name__ == "__main__":
    items = generate_inventory()
    db = {
        "studios": STUDIOS,
        "users": DEFAULT_USERS,
        "items": items,
        "history": [],
        "damages": []
    }
    
    out_path = os.path.join(os.path.dirname(__file__), "initial_db.json")
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(db, f, ensure_ascii=False, indent=2)
        
    print(f"Ümumi generasiya edilmiş fərdi avadanlıq sayı: {len(items)}")
    print(f"Fayl yazıldı: {out_path}")
