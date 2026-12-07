# bek-browser — reja

Desktop uchun yangi avlod brauzeri: oddiy saytlar, WASM-native ilovalar va
ularning store'i — bitta oynada. Avval Linux, keyin Windows.

## Farqi nimada

Web dvigatel bizniki emas, shuning uchun saytlarni ochishda maqsad — Chrome'dan
"yaxshiroq" emas, to'liq va qulay brauzer bo'lish. Yangilik native qatlamda:

- **Ilova havoladan ochiladi**, o'rnatishsiz, lekin native: JavaScript yo'q,
  sahifani brauzerning o'z dvigateli chizadi, Rust ilovasi 50–165 KB.
- **Har ilova sandbox ichida** (wasmtime). U nima qila olishi WIT'da yozilgan,
  ruxsatni foydalanuvchi beradi.
- **Istalgan til:** Rust, C, Python, C# — bek-sdk'ning `bek-app` vositasi
  bilan.
- **Saytdan ilovaga ko'prik:** sayt `<link rel="bek-app" href="…wasm">` bilan
  o'zining native versiyasini e'lon qiladi; manzil satrida "Ilova sifatida
  ochish" chiqadi.
- **Store brauzerning o'zida:** boshlang'ich sahifa — store.

## Arxitektura

```
┌ oyna ─────────────────────────────────────────────────────┐
│ yuqori panel: tablar, manzil satri, ← → ⟳, menyu          │  Bek UI sahifa
├───────────────────────────────────────────────────────────┤
│ sahifa maydoni, har tab o'z dvigatelida:                  │
│   https://…           → WebKitGTK (WebKitWebView)          │
│   .wasm, bek://, store → wasmtime + bek-dom + bek-render   │
└───────────────────────────────────────────────────────────┘
```

| Crate | Vazifasi |
|---|---|
| `crates/browser` | Platformadan mustaqil yadro: oynalar, tablar, tarix, manzil satri, yuqori panel sahifasi, native tablar, store. GTK'ga tegmaydi, ekransiz sinaladi. |
| `crates/linux` | Linux old qismi: GTK 4 oynasi, WebKitGTK 6.0 tablar, sichqoncha, klaviatura, IME, HiDPI. |
| `crates/bek-browser` | Dastur (`bek-browser`): platformaga qarab old qismni tanlaydi. |
| `xtask` | `check`, `run`, `shot`. |

**Ma'lumot oqimi:** old qism voqealarni (bosish, yozish, sahifa sarlavhasi
o'zgardi, yuklandi…) yadroga `Event` sifatida beradi; yadro holatini yangilab,
`Effect`'lar qaytaradi (tab och, URL'ga o't, tabni ko'rsat, panelni qayta
chiz). Shu tufayli brauzerning hamma mantig'i GTK'siz sinaladi, Windows'ga esa
faqat old qism yoziladi.

**Yuqori panel o'zi Bek UI sahifa:** belgilash va CSS `crates/browser/ui/` papkasida,
bek-dom'da quriladi, bek-page bilan chiziladi — telefon ilovalari bilan bitta
dvigatel. Shu tufayli panel Linux'da ham, Windows'da ham bir xil ko'rinadi.
Oyna sarlavhasini (sudrash, yig'ish, yopish) ham panel o'zi chizadi.

**Chizish:** bek-render CPU'da (tiny-skia) premultiplied RGBA chizadi; GTK
uni `GdkMemoryTexture` sifatida GPU'ga beradi. HiDPI'da sahifa qurilma
piksellarida chiziladi.

## Dvigatellar

**Web — WebKitGTK 6.0.** Har web tab o'z `WebKitWebView`'iga ega. Hammasi bitta
`NetworkSession`'da (cookie va kesh umumiy); maxfiy oyna — vaqtinchalik
session. Yashirin tab tirik qoladi (`GtkStack`): forma, video, chat
yo'qolmaydi. Web jarayonlar WebKit'ning o'z sandbox'ida (bubblewrap).

**Native — wasmtime + bek-sdk.** Ilova bek-sdk'ning `phone-app` dunyosida
yoziladi (`apphost`, `page`, `render`, bek-dom). Brauzer telefonga xos
imkoniyatlarni (qo'ng'iroq, SMS, kontaktlar, kamera, budilnik) bermaydi — ular
"yo'q" deb javob qaytaradi. Desktopga xos interfeyslar kerak bo'lganda
qo'shiladi, faqat qo'shish bilan (WIT o'zgarmaydi, kengayadi).

## Manzil satri

| Yozilgan | Ochiladi |
|---|---|
| `https://…`, `example.com`, `localhost:8000` | web tab |
| `….wasm` (URL yoki fayl), `bek://<nashriyot>/<ilova>`, store'dagi nom | native tab |
| boshqa matn | qidiruv (standart: DuckDuckGo, sozlamalarda o'zgaradi) |

Ro'yxatdagi nom va mavjud fayl manzil taxminidan ustun turadi: taxmin hech
qachon bor narsani yopib qo'ymaydi.

## Store

- Registry — JSON: nom, sarlavha, tavsif, ikon, manba URL, SHA-256, versiya,
  nashriyot imzosi (bek-sdk'ning `package`'i).
- O'rnatilgan ilova `~/.local/share/bek-browser/apps/`'da, ma'lumotlari
  alohida; o'chirilsa ma'lumotlari ham ketadi (so'rab).
- Har ilovaning ruxsatlar sahifasi: manifestdagi `needs` va tarmoq manzillari.

## Xavfsizlik

- Panel (manzil satri, tablar) faqat brauzerniki: na sayt, na ilova unga
  yeta oladi.
- Native ilova: wasmtime sandbox, vaqt va xotira chegaralari (`apphost`).
- Saytdan ilovaga ko'prik faqat taklif qiladi; ilova foydalanuvchi bosgandagina
  ochiladi.

## Sinov

- Yadro — unit testlar, GTK'siz.
- `cargo xtask shot` brauzerni Xvfb'da ochib, oynani PNG'ga oladi; panel va
  native sahifalar oltin rasmlarga solishtiriladi, web sahifalar mahalliy test
  sahifalaridan (`tests/pages`), internetsiz.
- Har ekran ko'rib chiqilmaguncha ish tugagan hisoblanmaydi.

## Tarqatish

- `.deb` (`libgtk-4-1`, `libwebkitgtk-6.0-4`'ga bog'liq), Flatpak (GNOME
  runtime'da WebKitGTK 6.0 bor). AppImage yo'q: WebKitGTK yordamchi
  jarayonlarini mutlaq yo'llardan ishga tushiradi.
- Standart brauzer bo'lish: `.desktop` fayl `x-scheme-handler/http(s)` bilan.

## Hozircha qilinmaydi

Kengaytmalar (extensions), sinxronlash, DRM (Widevine), Chromium.

## Kod uslubi

`docs/code-style.md`.
