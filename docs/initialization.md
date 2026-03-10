roxit-fw — Project Initialization
==============================

> **Date**: 2026-03-08
> **Template**: `esp-rs/esp-idf-template` (cargo variant)
> **Target**: ESP32-S3 (Xtensa, std, ESP-IDF v5.5.3)

* * *

Prerequisites
-------------

Before creating this project, the following tools were installed:

```
# . Espressif dev 
brew install libgcrypt glib pixman sdl2 libslirp dfu-util cmake
brew tap espressif/eim
brew install eim
eim list
eim install


# . Espressif Rust toolchain installer
cargo install cargo-generate
cargo install espup
espup install --export-file ~/export-esp.sh   # installs "esp" Rust toolchain + Xtensa LLVM
source ~/export-esp.sh                        # also add this to your ~/.zshrc


# . Linker proxy (bridges Cargo to ESP-IDF's xtensa-gcc linker)
cargo install ldproxy

# . Flash tool (uploads firmware to ESP32 via USB)
cargo install espflash

# . Project generator
cargo install cargo-generate

```

### Verify prerequisites

```
rustup toolchain list          # should show "esp (active)" 
which ldproxy                  # should resolve
which espflash                 # should resolve
which cargo-generate           # should resolve

```

* * *

Project Generation
------------------

Created from the official ESP-RS template:

```
cd ~/Documents/personal/lyra
cargo generate esp-rs/esp-idf-template cargo

```

Interactive prompts answered:

*   **Project name**: `roxit-fw`
*   **MCU**: `esp32s3`
*   **Configure advanced template options?**: `false`

This generated the following scaffold:

```
roxit-fw/
├── .cargo/
│   └── config.toml          # Build target, linker, runner, ESP-IDF version
├── Cargo.toml               # Package metadata + esp-idf-svc dependency
├── build.rs                 # ESP-IDF build system bridge (embuild)
├── rust-toolchain.toml      # Selects the "esp" Rust toolchain
├── sdkconfig.defaults       # ESP-IDF SDK configuration overrides
└── src/
    └── main.rs              # Hello world entry point

```

* * *

What Each File Does
-------------------

### `.cargo/config.toml`

```
[build]
target = "xtensa-esp32s3-espidf"      # Cross-compile target triple

[target.xtensa-esp32s3-espidf]
linker = "ldproxy"                     # Linker proxy for ESP-IDF
runner = "espflash flash --monitor"    # `cargo run` = flash + serial monitor
rustflags = ["--cfg", "espidf_time64"] # -bit time_t

[unstable]
build-std = ["std", "panic_abort"]     # Rebuild std for our target

[env]
MCU = "esp32s3"
ESP_IDF_VERSION = "v5.5.3"            # Pinned ESP-IDF version

```

**Key insight**: `build-std` means Cargo compiles Rust's standard library from source for Xtensa. This is necessary because pre-built `std` doesn't exist for this target.

### `Cargo.toml`

```
[package]
name = "roxit-fw"
version = "0.1.0"
edition = "2021"
resolver = "2"

[dependencies]
log = "0.4"                            # Logging facade
esp-idf-svc = "0.51"                  # ESP-IDF services (WiFi, NTP, NVS, logging)

[build-dependencies]
embuild = "0.33"                       # ESP-IDF ↔ Cargo build bridge

```

`esp-idf-svc` transitively pulls in `esp-idf-hal` (safe HAL) and `esp-idf-sys` (raw FFI bindings). The template starts minimal — we'll expand this with Embassy, embedded-graphics, etc.

### `build.rs`

```
fn main() {
    embuild::espidf::sysenv::output();
}

```

One line that bridges two build systems — emits `cargo:` directives telling the Rust linker where all ESP-IDF C libraries live (FreeRTOS, WiFi stack, GPIO drivers, etc.).

### `rust-toolchain.toml`

```
[toolchain]
channel = "esp"

```

Selects Espressif's fork of the Rust compiler (adds Xtensa support). Will be expanded with `components` and `targets`.

### `sdkconfig.defaults`

```
CONFIG_ESP_MAIN_TASK_STACK_SIZE=

```

Override for ESP-IDF's default 3KB main task stack. Rust needs more. Will be expanded significantly.

### `src/main.rs`

```
fn main() {
    esp_idf_svc::sys::link_patches();    // Required: links ESP-IDF runtime patches
    esp_idf_svc::log::EspLogger::initialize_default();  // Connect log crate to ESP UART
    log::info!("Hello, world!");
}

```

The minimal ESP32 Rust program: initialize logging, print to serial.

* * *

Build & Flash
-------------

> **⚠️ Important**: Before building, source `~/export-esp.sh` (created by `espup install`).
> Do **not** source the `eim`-generated `activate_idf_v5.5.3.sh` before `cargo build` —
> its Python virtualenv activation conflicts with `esp-idf-sys`'s own IDF bootstrapping.

### First build (compiles ESP-IDF + Rust — takes 5-15 minutes first time)

```
cd roxit-fw
source ~/export-esp.sh
cargo build

```

### Flash to device + monitor serial output

```
cargo run
# or explicitly:
espflash flash target/xtensa-esp32s3-espidf/debug/roxit-fw --monitor

```

### Release build (smaller binary, LTO)

```
cargo build --release

```

* * *

Architecture Layers (Planned)
-----------------------------

roxit-fw follows the same layered sedimentary metaphor as its name — each layer is thin, distinct, and compressed tightly against the next:

```
┌─────────────────────────────────────────────┐
│  UI Layer           (views, components,      │
│                      canvas, theme, icons)   │
├─────────────────────────────────────────────┤
│  Task Layer         (event loop, onetime,    │
│                      lifetime tasks)         │
├─────────────────────────────────────────────┤
│  Application Layer  (state machine, input    │
│                      abstraction, power mgr) │
├─────────────────────────────────────────────┤
│  Driver Layer       (display, RTC, battery,  │
│                      touch — trait-based)     │
├─────────────────────────────────────────────┤
│  Board Layer        (pin config, SPI/I2C     │
│                      bus setup, peripherals) │
├─────────────────────────────────────────────┤
│  Config Layer       (single source of truth  │
│                      for all HW constants)   │
├─────────────────────────────────────────────┤
│  Async Runtime      (Embassy executor,       │
│                      time driver, channels)  │
├─────────────────────────────────────────────┤
│  ESP-IDF + HAL      (esp-idf-svc/hal/sys,   │
│                      FreeRTOS, WiFi, GPIO)   │
├─────────────────────────────────────────────┤
│  Hardware           (ESP32-S3 silicon)       │
└─────────────────────────────────────────────┘

```

### Dependency Stack (to be added)

Crate

Purpose

`esp-idf-hal`

Safe GPIO, SPI, I2C, ADC abstractions

`esp-idf-svc`

WiFi, NTP, NVS, logging services

`esp-idf-sys`

Raw FFI to ESP-IDF C SDK

`embedded-hal`

Hardware-agnostic trait definitions

`embedded-graphics`

2D drawing primitives (text, shapes, images)

`embassy-executor`

Async task executor

`embassy-time`

Async timers and delays

`embassy-sync`

Async channels and mutexes

`embassy-futures`

`select()`, `join()` combinators

`chrono`

Date/time formatting

`static_cell`

Safe `&'static` references at runtime

`critical-section`

Platform-agnostic interrupt-safe locking

### Design Principles

1.  **Hardware-agnostic** — All pin numbers, bus configs, and display parameters live in `config.rs`. Porting = changing one file.
2.  **Trait-based drivers** — `DisplayDriver`, `InputMapper` traits. Swap displays/input without touching the UI.
3.  **Elm Architecture** — Centralized `AppState` + pure view functions + action-based updates.
4.  **Actor Model** — Threads communicate via typed Embassy channels, never shared mutable state.
5.  **Configurable, not hard-coded** — No magic numbers outside `config.rs`.