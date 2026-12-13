# Запуск і збірка

У Windows x64 встановіть [засоби C++ та Windows SDK](https://v2.tauri.app/start/prerequisites/), [Rust через rustup](https://rustup.rs/), [Node.js LTS](https://nodejs.org/) і WebView2 Evergreen. Виберіть Rust stable для x86_64-pc-windows-msvc. Після встановлення відкрийте новий термінал.

Перевірте `rustc -V`, `cargo -V` та `node -v`. Під час розробки використано Rust 1.100.1, Node.js 26.15.0, Tauri 2.13, React 19.3, TypeScript 7 і Vite 8.4. Точні залежності збережено в Cargo.lock і package-lock.json.

## Режим розробки

У корені проєкту виконайте в PowerShell:

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

Tauri сам запускає Vite на 127.0.0.1:1420. Самостійний запуск Vite в браузері не забезпечує доступу до команд Rust. Якщо порт зайнятий, закрийте попередній сеанс розробки. Якщо Windows не знаходить link.exe, перевірте компоненти C++ у Visual Studio Installer.

## Перевірки

```powershell
npm.cmd test
npm.cmd run build
Push-Location src-tauri
cargo test --locked
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
Pop-Location
```

Тести Rust потребують локальної папки TEMP на NTFS та доступу до Windows Shell. Тест кошика працює з одним новим файлом, який відновлюється в межах цього самого тесту.

GitHub Actions запускає ці перевірки на Windows для змін у `main` і запитів на злиття. Перевірку `recycle_restore` виконуйте локально в сеансі з Провідником. На сервері CI її пропущено.

## Пакування

Закрийте запущений із target екземпляр програми. У корені проєкту виконайте `npm.cmd run tauri build`. Для збірки без інсталятора виконайте `npm.cmd run tauri build -- --no-bundle`.

Готовий застосунок — `src-tauri/target/release/MFTree.exe`. Пакет NSIS створюється у `src-tauri/target/release/bundle/nsis/`. Під час першої збірки потрібен доступ до мережі для отримання залежностей, NSIS та автономного пакета WebView2. Інсталятор налаштовано на поточного користувача й автономний режим WebView2. Він не має цифрового підпису.

Оригінал піктограми зберігається в assets/logo.svg. Після редагування запустіть `npm.cmd run tauri icon -- assets/logo.svg --output .local/icons` і скопіюйте потрібні Windows ICO та PNG до src-tauri/icons. Перевірте 16, 24, 32, 48, 64 і 256 px.
