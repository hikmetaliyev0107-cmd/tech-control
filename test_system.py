"""
Tech Control - Comprehensive System Test Suite
Tests atomic operations, concurrency locking, kit atomic availability, handovers, returns, and damage resolution.
"""

import requests
import json

BASE_URL = "http://localhost:8000"

def run_tests():
    print("=" * 60)
    print("        TECH CONTROL - TEST SÜİTİ")
    print("=" * 60)

    # 1. Check state
    r = requests.get(f"{BASE_URL}/api/state")
    assert r.status_code == 200, "State endpoint failed"
    state = r.json()
    print(f"[OK] State yükləndi: {len(state['items'])} avadanlıq, {len(state['kits'])} dəst, {len(state['users'])} istifadəçi")

    # 2. Test One-Touch Checkout
    test_item = "CAM-FX6-01"
    r = requests.post(f"{BASE_URL}/api/action/checkout", json={
        "item_code": test_item,
        "user_id": "u2",
        "note": "Sınaq çəkilişi"
    })
    assert r.status_code == 200, f"Checkout failed: {r.text}"
    print(f"[OK] 1-Toxunuşla Götürmə uğurlu: {r.json()['message']}")

    # 3. Test Concurrency Locking (Double checkout race condition)
    r_conflict = requests.post(f"{BASE_URL}/api/action/checkout", json={
        "item_code": test_item,
        "user_id": "u3"
    })
    assert r_conflict.status_code == 409, "Concurrency lock failed to catch duplicate checkout!"
    print(f"[OK] Konflikt və ikiqat götürmə bloklandı: {r_conflict.json()['detail']}")

    # 4. Test Peer-to-Peer Handover (u2 -> u3 with defect note)
    r_handover = requests.post(f"{BASE_URL}/api/action/handover", json={
        "item_code": test_item,
        "from_user_id": "u2",
        "to_user_id": "u3",
        "condition_confirmed": False,
        "damage_note": "Objektiv kənarında kiçik cızıq aşkarlandı"
    })
    assert r_handover.status_code == 200, f"Handover failed: {r_handover.text}"
    print(f"[OK] Əldən-ələ təhvil və qüsur aktı uğurlu: {r_handover.json()['message']}")

    # 5. Test Return
    r_return = requests.post(f"{BASE_URL}/api/action/return", json={
        "item_code": test_item,
        "user_id": "u3",
        "studio_id": "baza"
    })
    assert r_return.status_code == 200, f"Return failed: {r_return.text}"
    print(f"[OK] Bazaya qaytarılma uğurlu: {r_return.json()['message']}")

    # 6. Test Kit Atomic Checkout (Standart Çəkiliş Paketi)
    r_kit = requests.post(f"{BASE_URL}/api/action/kit/checkout", json={
        "kit_id": "kit_std",
        "user_id": "u4"
    })
    assert r_kit.status_code == 200, f"Kit checkout failed: {r_kit.text}"
    print(f"[OK] Dəst 1 toxunuşla götürüldü: {r_kit.json()['message']}")

    # 7. Test Kit Missing Items Rollback
    # Try to checkout 10 units of an unavailable kit or drain items
    # Create a test kit that requires 100 Sony FX7 cameras (which do not exist in stock)
    r_fake_kit = requests.post(f"{BASE_URL}/api/kits/create", json={
        "name": "TEST NƏHƏNG DƏST",
        "description": "Mövcud olmayan sayda avadanlıq tələb edən dəst",
        "icon": "🎬",
        "user_id": "u1",
        "items": [{"category": "Kameralar", "model_name": "Sony FS7", "quantity": 10}]
    })
    assert r_fake_kit.status_code == 200
    fake_kit_id = r_fake_kit.json()["kit_id"]

    r_kit_fail = requests.post(f"{BASE_URL}/api/action/kit/checkout", json={
        "kit_id": fake_kit_id,
        "user_id": "u5"
    })
    assert r_kit_fail.status_code == 409, "Missing kit items should fail atomically!"
    print(f"[OK] Natamam dəst atomik olaraq bloklandı və xəbərdarlıq verildi: {r_kit_fail.json()['message']}")

    # Clean up fake kit
    requests.post(f"{BASE_URL}/api/kits/delete/{fake_kit_id}")

    # 8. Test Damage Resolution
    r_state = requests.get(f"{BASE_URL}/api/state").json()
    unresolved_dmg = [d for d in r_state["damages"] if not d["resolved"]]
    if unresolved_dmg:
        target_dmg = unresolved_dmg[0]
        r_res = requests.post(f"{BASE_URL}/api/action/resolve-damage", json={
            "damage_id": target_dmg["id"],
            "user_id": "u1",
            "note": "Usta tərəfindən cilalandı və təmir olundu"
        })
        assert r_res.status_code == 200, f"Resolve damage failed: {r_res.text}"
        print(f"[OK] Zədə təmir olundu kimi təsdiqləndi: {r_res.json()['message']}")

    # 9. Test Backup Export
    r_backup = requests.get(f"{BASE_URL}/api/backup")
    assert r_backup.status_code == 200
    print(f"[OK] Database Backup ixracı uğurlu (Fayl ölçüsü: {len(r_backup.content)} bayt)")

    # 10. Test APK Endpoint
    r_apk = requests.get(f"{BASE_URL}/api/apk/techcontrol.apk")
    assert r_apk.status_code == 200, "APK download endpoint failed"
    print(f"[OK] Android APK yükləmə nöqtəsi aktivdir (Ölçü: {len(r_apk.content)} bayt)")

    print("=" * 60)
    print("       BÜTÜN 10 TEST UĞURLA TAMAMLANDI!")
    print("=" * 60)

if __name__ == "__main__":
    run_tests()
