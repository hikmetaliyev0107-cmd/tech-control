# 📹 TECH CONTROL — İSTİFADƏÇİ VƏ ADMİN TƏLİMATI

Bu sənəd **Tech Control** avadanlıq idarəetmə sisteminin tam istifadə və idarəetmə qaydalarını ehtiva edir.

---

## 🚀 1. Tətbiqə Giriş və Quraşdırma

### 📱 Android Telefonlara Quraşdırma (APK)
1. Telefonun brauzerində bu linki açın: **`/download`**  
   *(və ya birbaşa: [TechControl.apk](file:///C:/Users/Rzazada/.gemini/antigravity/scratch/media-gear-tracker/TechControl.apk))*
2. **«⬇️ Android APK Yüklə»** düyməsinə toxunun və faylı quraşdırın.
3. Telefonun menyusunda **Tech Control** ikonası yaranacaq. Tətbiqi açanda brauzer zolağı olmadan, tam ekran işləyəcək.

### 🍏 iPhone (iOS) İstifadəçiləri üçün
1. Safari brauzerində əsas linki açın.
2. Ekranın aşağısındakı **Paylaş (Share)** düyməsinə (ox işarəsi) vurun.
3. **«Ana Ekrana Əlavə Et» (Add to Home Screen)** seçin.
4. Tətbiq birbaşa telefonunuzun ekranına proqram kimi düşəcək.

---

## 👥 2. İstifadəçi Girişi və Rollar

Sistemdə 3 növ rol mövcuddur:
* **ADMIN (Rəhbər):** Bütün avadanlıqlara tam nəzarət, yeni texnika əlavə etmək, status dəyişmək, yeni çəkiliş dəstləri yaratmaq, işçilərin adlarını və rollarını redaktə etmək, bazanın nüsxəsini (backup) çıxarmaq.
* **OPERATOR:** Avadanlıq götürmək (✋), qaytarmaq (↩), çəkilişdə həmkarından təhvil almaq (🤝), zədə bildirmək.
* **VIEWER:** Yalnız baxış rejimi (avadanlıqların kimdə olduğunu görür, amma götürə və ya dəyişə bilməz).

Tətbiqə daxil olanda siyahıdan öz adınıza toxunmağınız kifayətdir.

---

## 🎯 3. Əsas Əməliyyatlar (Heç bir QR kod olmadan!)

### A. Avadanlığı 1 Toxunuşla Götürmək
1. **Anbar** bölməsində istədiyiniz avadanlığı tapın (axtarış zolağından və ya kateqoriya filtrlərindən istifadə edə bilərsiniz).
2. Yanındakı **✋ GÖTÜR** düyməsinə toxunun.
3. Avadanlıq dərhal sizin adınıza rəsmiləşir və ən yuxarıdakı **«MƏNDƏ OLANLAR»** bölməsinə əlavə olunur.

### B. Avadanlığı Qaytarmaq
1. Ən yuxarıdakı **«MƏNDƏ OLANLAR»** zolağında qaytarmaq istədiyiniz texnikanın üzərindəki **↩ Qaytar** düyməsinə toxunun.
2. Təsdiq pəncərəsində təhvil verdiyiniz məkanı (məs: Əsas Baza, S1, S2 və s.) seçib **«Bəli, Qaytar»** vurun.
3. Texnika dərhal sizin məsuliyyətinizdən çıxır və anbarda "Hazır" statusuna keçir.

### C. Çəkilişdə Əldən-ələ Təhvil Almaq («Kimdə Nə Var?»)
1. Aşağı menyudan **«👥 Kimdə Nə»** tabına keçin.
2. Texnikanı aldığınız həmkarınızın kartını tapın (məsələn, Rəşad).
3. Onun əlində olan kameranın yanındakı **«🤝 MƏNƏ KEÇDİ»** düyməsinə toxunun.
4. **Əgər salamatdırsa:** **«🤝 Salamat təhvil aldım»** vurun — məsuliyyət dərhal sizə keçir.
5. **Əgər cızıq/qüsur varsa:** **«⚠️ Zədə var»** seçib telefonla zədənin şəklini çəkin — bu halda zədə köhnə sahibin adına akt kimi yazılır, siz isə təmiz məsuliyyətlə qəbul edirsiniz.

### D. Dəst / Kit Sistemi (Standart Çəkiliş Paketləri)
1. **«🎒 Dəstlər»** bölməsinə keçin.
2. Əgər dəstdəki bütün avadanlıqlar anbarda varsa, yaşıl **«🎒 DƏSTİ 1 TOXUNUŞLA GÖTÜR»** düyməsinə toxunun — bütün paket 1 saniyədə sizin adınıza yazılır.
3. Əgər hər hansı bir əşya belə çatmırsa, sistem avtomatik xəbərdarlıq edir:  
   *«Dəst natamamdır! Çatışmayan avadanlıqlar: Sony FX3 (hazırda Rəşaddadır)»*  
   Və heç bir yarımçıq götürməyə icazə vermir.

---

## 🛠️ 4. Admin İdarəetmə Funksiyaları

Yalnız **ADMIN** rolunda olan şəxslər üçün aşağı menyuda **«⚙️ İdarə»** bölməsi açılır:
1. **Yeni Avadanlıq Əlavə Et:** Modelin adı, kateqoriyası, unikal kod prefiksi (məs: `CAM-FX3`) və sayını daxil edərək bazaya tək kliklə əlavə edir.
2. **Yeni Dəst Yarat:** Çəkiliş növünə uyğun olaraq istənilən sayda kamera, obyektiv, batareya və ştativi seçib yeni hazır paket yarada bilərsiniz.
3. **İşçilərin Adlarını və Rollarını Dəyiş:** Əməkdaşların adlarını yeniləmək və onların rolunu (Admin, Operator, Viewer) dəyişmək mümkündür.
4. **Baza Nüsxəsi (Backup):** Tək kliklə SQLite verilənlər bazasının tam arxiv faylını kompüterə yükləyir.

---

## 🚨 5. Zədə və Təmir Sistemi
1. İstənilən işçi **«⚠️ Zədə»** bölməsindən telefonla şəkil çəkərək qüsur bildirə bilər.
2. Texnika təmir olunduqdan sonra usta və ya rəhbər həmin qeydin altındakı **«✅ TƏMİR OLUNDU / ZƏDƏ HƏLL EDİLDİ»** düyməsinə basır.
3. Avadanlıq dərhal sistemdə yenidən **«Sağlam»** statusuna qayıdır və təmir edən şəxsin adı ilə tarixçəyə qeyd olunur.
