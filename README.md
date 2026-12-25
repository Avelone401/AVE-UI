<h1 align="center">
  <img src="src/static/icons/app/icon.svg" width="44" align="top" alt="" />
  AVE UI
</h1>

Windows için açık kaynaklı masaüstü ortamı: durum çubuğu, dock, başlat menüsü, açılır paneller, duvar kağıtları ve
pencere yöneticisi. Görünümü temalarla değişir.

_AVE UI is an open source desktop environment for Windows, a modified version of Seelen UI with a hand written Turkish
translation._

## Seelen UI ile ilişkisi

AVE UI, [Seelen UI](https://github.com/eythaann/Seelen-UI) 2.9.0 sürümünün **değiştirilmiş hâlidir**. Değişiklikler 23
Aralık 2026'da başladı. Seelen Inc. ile bir bağı yoktur; sorunlar için onlara değil bu depoya yazın.

Seelen UI'dan farkları:

- Kendi adı, simgesi ve ayar klasörü var. Seelen UI kuruluysa yanında durur, dosyalarına dokunmaz. İkisi de görev
  çubuğunun yerine geçtiği için aynı anda çalışamazlar.
- İlk açılışta isterseniz Seelen UI'daki ayarlarınızı ve duvar kağıtlarınızı kopyalar.
- Türkçe metinler elle yazıldı.
- Kullanım bilgisi göndermez. Seelen hesabı, bulut yedeği ve siteden tek tıkla yükleme yoktur; temalar ve eklentiler
  `.slu` dosyasından yüklenir.
- Ses penceresinde her uygulamanın sesi ayrı ayarlanır. Birini ana kanal seçerseniz klavyenin ses düğmesi yalnızca onu
  açıp kısar.
- Oyun ya da tam ekran bir uygulama öndeyken duvar kağıdı kendiliğinden değişmez.
- Durum çubuğu ve dock saydam değildir, böylece Windows yazıları keskinleştirebilir.
- Dock elle gizlenip geri getirilebilir (`Win+Shift+H`) ve durum çubuğuyla tek bir çubukta birleştirilebilir. Otomatik
  gizlenirken dikkat isteyen bir uygulama yüzünden pencerelerin üstünde kalmaz.
- Küçültülen büyük pencereler Alt+Tab ile bırakıldıkları ekranda açılır, ana ekrana kaymaz.
- Duvar kağıdını isterseniz Windows'un kendi slayt gösterisi değiştirir.
- Çubuğa ses görselleştiricisi, bellek kullanımı ve Discord'daki ses kanalınız eklenebilir; öğeler sürüklenerek
  sıralanır.
- Equalizer APO kuruluysa ses penceresinden ekolayzer açılır.
- Oyun modu animasyonları ve pencere önizlemelerini durdurur, bildirimleri susturur.
- 42 yeni görünüm içerir. 16'sının renkleri ve çizimleri [Site Sniffer](https://github.com/Avelone401/site-sniffer)'dan
  gelir, fotoğrafların kaynağı [documentation/third-party.md](documentation/third-party.md) içindedir.

Seelen UI'ın kendi tanıtımı: [documentation/seelen-ui-readme.md](documentation/seelen-ui-readme.md)

## Derleme

Gerekenler: Windows 10 veya 11, Node.js 24, Rust (sürümü `rust-toolchain.toml` seçer) ve Visual Studio C++ araçları.

```powershell
npm ci
npm run build:lib
npm run build:ui -- --production
cargo build --profile ave -p avehk
npx tauri build -- --profile ave
```

Depo şu an tek başına derlenmez: `src/Cargo.toml`, bu klasörün yanında `AVE-Rust` ve `Temalar/Rust` klasörlerini arar.
Rust ile çizilen parçaları içeren bu iki klasör henüz yayımlanmadı.

Kod kuralları [AGENTS.md](AGENTS.md) dosyasındadır.

## Lisans

[AGPL-3.0](LICENSE). Seelen UI'ın telif hakkı Seelen Inc. ve katkıda bulunanlara aittir. Programı değiştirip
dağıtırsanız kaynak kodunu da aynı lisansla paylaşmanız gerekir. Hiçbir garantisi yoktur.
