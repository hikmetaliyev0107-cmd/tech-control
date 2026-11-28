# 🛠️ TECH CONTROL — TEXNİKİ SƏNƏDLƏŞDİRMƏ VƏ ARXİTEKTURA

Bu sənəd **Tech Control** avadanlıq idarəetmə sisteminin arxitekturasını, verilənlər bazası strukturunu, API son nöqtələrini və təhlükəsizlik mexanizmlərini əks etdirir.

---

## 1. Arxitektura İcmalı

```
┌────────────────────────────────────────────────────────┐
│               İSTİFADƏÇİ İNTERFEYSİ                    │
│   Android APK (WebView)  /  iOS Standalone (WebClip)   │
│   HTML5 + Vanilla ES6+ JS + CSS3 (Tech-Orange Dark/Light)│
└───────────────────────────┬────────────────────────────┘
                            │ HTTPS / REST API
┌───────────────────────────▼────────────────────────────┐
│                    BACKEND (FastAPI)                   │
│   • Asinxron Uvicorn Server (Port 8000)                │
│   • Rol və İcazə Yoxlaması (RBAC)                      │
│   • Cloudflare Tunnel (HTTPS Bypass)                   │
└───────────────────────────┬────────────────────────────┘
                            │ Atomik Transaction (ACID)
┌───────────────────────────▼────────────────────────────┐
│               VERİLƏNLƏR BAZASI (SQLite)               │
│   • tech_control.db (WAL Mode + Thread Locks)          │
│   • İkiqat Götürməyə Qarşı Row-Level Lock              │
│   • İmmutable Audit Trail (Silinməz Tarixçə)           │
└────────────────────────────────────────────────────────┘
```

---

## 2. Verilənlər Bazası Sxemi (SQLite)

Verilənlər bazası `data/tech_control.db` faylında saxlanılır. **Write-Ahead Logging (WAL)** rejimində işləyir ki, eyni vaxtda çoxsaylı oxuma və yazma sorğularında bloklanma olmasın.

### Cədvəllər:
1. `items`: 170 ədəd fərdi avadanlıq (`code`, `name`, `category`, `unit_number`, `current_holder_id`, `current_location`, `status`, `condition`).
2. `users`: 9 əməkdaş profili (`id`, `name`, `role` [ADMIN/OPERATOR/VIEWER], `phone`, `avatar`).
3. `studios`: 6 məkan (`baza`, `s1`..`s5`).
4. `kits` & `kit_items`: Hazır çəkiliş dəstləri və tərkibindəki komponentlər.
5. `damages`: Qeydə alınmış zədələr, şəkillər, məsul şəxs və təmir statusu (`resolved`, `resolved_by`, `resolved_at`).
6. `history`: Bütün əməliyyatların dəyişdirilməz xronoloji audit jurnalı (`action`, `item_code`, `from_user`, `to_user`, `timestamp`).

---

## 3. Atomik Tranzaksiyalar və İkiqat Götürmənin Qarşısının Alınması

Sistemdə iki operatorun eyni vaxtda eyni avadanlığa basması halında konfliktin qarşısını almaq üçün **`BEGIN IMMEDIATE`** tranzaksiya kilidindən istifadə olunur:

```python
# Nümunə: server.py daxilində atomik kilid
c.execute("BEGIN IMMEDIATE")
c.execute("SELECT status FROM items WHERE code = ?", (req.item_code,))
item = c.fetchone()
if item["status"] != "available":
    raise HTTPException(status_code=409, detail="Bu avadanlıq artıq götürülüb!")
```
* **Nəticə:** Birinci millisaniyədə çatan istifadəçinin əməliyyatı təsdiqlənir; ikinci istifadəçiyə dərhal xəbərdarlıq verilir və heç bir halda avadanlıq iki nəfərin adına yazıla bilmir.

---

## 4. REST API Son Nöqtələri (Endpoints)

| Metod | Endpoint | Təsvir | İcazə |
|---|---|---|---|
| `GET` | `/api/state` | Bütün avadanlıqlar, işçilər, studiyalar, dəstlər və statistikalar | Hamı |
| `POST` | `/api/action/checkout` | Avadanlığı 1 toxunuşla götürmək | Operator / Admin |
| `POST` | `/api/action/handover` | Əldən-ələ təhvil almaq (təmiz və ya zədə aktı ilə) | Operator / Admin |
| `POST` | `/api/action/return` | Avadanlığı bazaya və ya studiyaya qaytarmaq | Operator / Admin |
| `POST` | `/api/action/kit/checkout` | Dəsti atomik yoxlayaraq 1 toxunuşla götürmək | Operator / Admin |
| `POST` | `/api/action/report-damage` | Fotoşəkillə zədə aktı qeyd etmək | Hamı |
| `POST` | `/api/action/resolve-damage` | Zədəni təmir edilmiş kimi qeyd edib texnikanı sazlamaq | Hamı |
| `POST` | `/api/kits/create` | Yeni çəkiliş dəsti yaratmaq | Yalnız Admin |
| `POST` | `/api/items/create` | Yeni avadanlıqları bazaya əlavə etmək | Yalnız Admin |
| `POST` | `/api/users/update` | İşçilərin adlarını və rollarını redaktə etmək | Yalnız Admin |
| `GET` | `/api/backup` | SQLite bazasının tam nüsxəsini yükləmək | Yalnız Admin |
| `GET` | `/download` | Mobil APK və iOS quraşdırma səhifəsi | Hamı |
| `GET` | `/api/apk/techcontrol.apk` | Rəsmi Android APK faylını yükləmək | Hamı |

---

## 5. Android APK Paketi

* Fayl ünvanı: `TechControl.apk` (Serverin kök qovluğunda yerləşir).
* WebView əsaslı doğma Android qabığıdır. 
* Tətbiq işə salındıqda birbaşa təhlükəsiz HTTPS bağlantısı ilə Tech Control platformasını açır, brauzer zolağını gizlədir və təmiz native mobil proqram təcrübəsi təmin edir.
