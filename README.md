# 📹 Media Gear Tracker — Kamera və Çəkiliş Avadanlıqları İdarəetmə Sistemi

Bu layihə media şirkətləri, prodakşn və TV komandaları üçün **anbardarsız**, **zəncirvari məsuliyyət (peer-to-peer)** məntiqi ilə işləyən mobil təhvil-təslim və texnika izləmə tətbiqidir.

---

## 🚀 Sistemi Necə İşə Salmaq Olar?

1. **Kompüterdən daxil olmaq üçün:**  
   Brauzerdə açın: [http://localhost:8000](http://localhost:8000)

2. **Telefondan (iOS və Android) daxil olmaq üçün:**  
   Telefonunuzu kompüterlə eyni Wi-Fi şəbəkəsinə qoşun və brauzerdə açın:  
   👉 **`http://192.168.7.181:8000`**

3. **Telefonda Proqram kimi (App) quraşdırmaq:**
   * **iPhone (Safari):** Aşağıdakı *Paylaş (Share)* düyməsini basın və **«Ana Ekrana Əlavə Et» (Add to Home Screen)** seçin.
   * **Android (Chrome):** Yuxarı sağdakı 3 nöqtəni vurun və **«Tətbiqi Quraşdır» (Install App)** seçin.
   * Artıq tətbiq hər iki platformada təmiz mobil app kimi açılacaq və kameraya birbaşa çıxışı olacaq.

---

## 🖨️ QR Kod Etiketlərinin Çap Edilməsi

Bütün 170 avadanlığın üzərinə yapışdırmaq üçün xüsusi dizayn edilmiş A4 etiket səhifəsi hazırdır:
* Brauzerdə açın: [http://localhost:8000/api/stickers](http://localhost:8000/api/stickers)  
  və ya birbaşa faylı açın: `qr_stickers_print.html`
* Klaviaturada **Ctrl + P** sıxaraq A4 yapışqanlı kağıza çap edin və avadanlıqların üzərinə yapışdırın.

---

## 🛠️ Sistemdə Nələr Qurulub?

1. **170 Fərdi Avadanlıq (48 Kateqoriya):**
   * Bütün Sony kameralar (FS7, FX6, FX3), obyektivlər (70-200, 24-70, 50mm), işıqlar, dayaqlar, softboxlar və aksesuarlar unikal kodlarla (`CAM-FX6-01`, `LENS-70-200-01` və s.) qeydiyyata alınıb.
2. **Studiyalar və Məkanlar:**
   * **Baza** (Əsas Anbar / Saxlanc)
   * **S1 — Fatimiyyə** (Tavanda asılı işıqlar)
   * **S2 — SMM** (📌 4 ədəd daimi kamera ştativi daimi buradadır!)
   * **S3 — Suraxanı**
   * **S4 — Məllimlər otağı**
   * **S5 — Xalid əmi gil**
3. **9 Nəfərlik Komanda Profili:**
   * Şifrə ilə vaxt itirmədən yuxarıdan öz adınızı seçirsiniz (Adları tətbiqdəki *«İşçilərin Adlarını Redaktə Et»* bölməsindən asanlıqla dəyişdirə bilərsiniz).
4. **Anbardarsız Zəncirvari Təhvil-Təslim:**
   * Texnika kimdədirsə sistemdə canlı görünür.
   * Çəkilişdə bir işçi digərindən texnika alanda QR kodu oxudur: ekranda dərhal *"Bu kamera hazırda [Rəşad]-dadır, təhvil alırsınız?"* çıxır.
   * Qəbul edən şəxs qüsur varsa telefonla dərhal şəklini çəkir və sistemdə zədə aktı açılır. Məsuliyyət əvvəlki sahibdə qalır, yeni sahib isə təmiz məsuliyyətlə qəbul edir.
