# Rust Calculator

Настраиваемый калькулятор в стиле Windows Calculator. Один исходный код для Windows, Linux и ChromeOS.

**Режимы:** Обычный, Инженерный (sin/cos/tan, ln/log, √, n!, DEG/RAD/GRAD), Программист (HEX/DEC/OCT/BIN, AND/OR/XOR/NOT, сдвиги).

**Кастомизация** (кнопка «Настройки», сохраняется между запусками): 4 темы (тёмная, светлая, AMOLED, океан), любой акцентный цвет, масштаб окна (также Ctrl +/−), размер шрифтов, высота кнопок, промежутки, скругление, число значащих цифр, «поверх всех окон».

**Клавиатура:** цифры и операторы, Enter или `=` — результат, Backspace, Esc/Delete — очистить, Ctrl+C/Ctrl+V.

## Установка Rust

Скачайте rustup с https://rustup.rs (на Windows — rustup-init.exe, нужны Visual Studio Build Tools с «Разработка классических приложений на C++»).

## Windows

```
cargo run --release
```
Готовый файл: `target\release\rust-calculator.exe`

## Linux (Ubuntu/Debian)

```
sudo apt install build-essential libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev libgl1-mesa-dev
cargo run --release
```
Файл: `target/release/rust-calculator`

## ChromeOS

ChromeOS запускает Linux-приложения в контейнере Crostini:

1. Настройки → Разработчики → включите «Среда разработки Linux».
2. В терминале Linux выполните команды из раздела «Linux» выше (контейнер — Debian).
3. Запуск: `cargo run --release`. Окно откроется как обычное приложение ChromeOS.

## Готовые сборки без установки Rust

Выложите папку на GitHub и запустите workflow **Build** (вкладка Actions). Он соберёт файлы для Windows x64, Linux x64 и Linux ARM64 (ARM-Chromebook).

## Тесты

```
cargo test
```
