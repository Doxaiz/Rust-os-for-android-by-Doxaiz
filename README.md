<div align="center">

<img src="assets/logo.svg" alt="DoxaizOS" width="220">

# DoxaizOS

**Проект облегчённой Android-системы для маломощных телефонов.**
Android-база (LineageOS/AOSP slim) · low-RAM профиль в духе Android Go · рабочий стол — [Doxaiz Launcher](https://github.com/Doxaiz/Doxaiz-android-launcher-) · новые собственные компоненты — Rust-first; выигрыш подтверждаем измерениями · **планируется GSI-поставка для совместимых устройств; готового проверенного образа пока нет**.

[![CI](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/workflows/ci.yml/badge.svg)](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/workflows/ci.yml)
[![Лицензия](https://img.shields.io/badge/лицензия-MIT-blue)](LICENSE)
[![База](https://img.shields.io/badge/AOSP-17%20(LineageOS%2024.0)-3ddc84?logo=android&logoColor=white)](docs/BUILD.md)

</div>

## Основное направление: готовая лёгкая база

По решению пользователя сначала используем **готовую LineageOS/TrebleDroid Vanilla**, проверяем её на целевом устройстве и только затем добавляем минимальный слой DoxaizOS с существующим Doxaiz Launcher. Не разрабатываем Android заново и не делаем новые Rust-службы условием первой рабочей версии. Pixel-подобный интерфейс не является доказательством скорости на 2 ГБ RAM.

**[Выбор базы и сравнение вариантов](docs/BASE-SELECTION.md)**: основной кандидат для оценки — готовая LineageOS Vanilla; точная версия/ABI/образ ещё требуют проверки. Сохранённый Android 17/LineageOS 24.0 build path — экспериментальная лаборатория, не выбранный готовый Redmi ROM. Готовый A64 Vanilla кандидат загружен в бесплатной лаборатории и прошёл gzip/header audit и read-only анализ: Android 14, ARM32 runtime; совместимость и boot ещё не проверены (см. решение по базе).

**Важно:** выбранный prebuilt пока не одобрен для повседневной установки: [в реальном образе найдены remote-support/debug конфигурации](docs/READY-BASE-SECURITY.md). Их runtime-активность неизвестна; устранение и повторная проверка ещё не выполнены. Это исследовательский кандидат, не готовый релиз DoxaizOS.

## Проверенный текущий результат

**Оценка готовности прошивки: ~25–30% (субъективная).** Релизный Launcher успешно установлен и открыт как HOME на Android Emulator API 29 / x86_64 / 2 ГБ RAM. [CI-доказательство и ограничения](docs/EMULATOR-RESULT.md). Это не загрузка DoxaizOS и не подтверждение работы на Redmi 9A; прошивочного образа пока нет.

**Новый firmware-эксперимент:** unshare → уменьшение ext4 → две remote-support замены реально выполнены на disposable prebuilt copy. Результат **2055127040 bytes (~1.914 GiB)**, на ~228 MiB больше исходного shared_blocks image, а не меньше. Сохранность content/metadata/xattrs/topology проверена; patch full-image diff — только 439 changed bytes в двух файлах, readback/fsck PASS. Копии удалены, boot/partition fit не проверены. [Evidence](docs/evidence/minimize-image-46867424515.json), [подробности](docs/READY-BASE-SECURITY.md). Финального образа для установки нет. **AVB-блокер:** у исходника есть footer/vbmeta, у преобразованных копий footer на EOF отсутствует; проверенная цепочка загрузки не сохранена, установка не одобрена. [AVB evidence](docs/evidence/avb-46882174699.json). Дополнительно: подпись исходника корректна для встроенного ключа, **совпадающего с общедоступным AVB test key**; это не подтверждает происхождение от издателя. [Authentication evidence](docs/evidence/vbmeta-authentication-47128290425.json).


Проверка собственной ОС: [лаборатория и критерии приёмки](docs/FIRMWARE-LAB.md). Проверка приложения не увеличивает оценку готовности прошивки.

## Зачем

Телефоны с **2 ГБ ОЗУ** сегодня получают тяжёлые вендорские прошивки, которые съедают до половины памяти на «сервисы». DoxaizOS отдаёт пользователю его собственную память: без Google Mobile Services, без лишних фоновых процессов, с системным low-RAM профилем и рабочим столом, который не мешает.

**Целевые показатели (2 ГБ ОЗУ; методика — [docs/PERFORMANCE.md](docs/PERFORMANCE.md)):**

| Метрика | Цель |
|---|---|
| Свободный ОЗУ через 1 мин после загрузки | ≥ 1,0 ГБ |
| PSS system_server | ≤ 220 МБ |
| Холодный старт HOME | ≤ 400 мс |
| Размер system-образа | ≤ 2,5 ГБ |

> Честно: это цели, ещё НЕ подтверждённые замерами DoxaizOS на Cuttlefish/железе. Первая проверка — на Cuttlefish, затем на реальном устройстве ([docs/ROADMAP.md](docs/ROADMAP.md)).

## Быстрый старт

1. **Сборка образа** (нужен ПК, ≥ 250 ГБ SSD, Linux x86_64):
   [docs/BUILD.md](docs/BUILD.md) — от `repo init` до `launch_cvd` и `adb install`.
2. **План GSI для совместимых устройств** (Treble сам по себе недостаточен): [docs/GSI.md](docs/GSI.md) — GSI-сборка `lunch doxaiz_arm64-userdebug`, прошивка через fastboot, безопасный тест через DSU.
3. **Что внутри и почему так**: [docs/RESEARCH.md](docs/RESEARCH.md) (исследование, источники) и [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
4. **Лаунчер как HOME**: [docs/LAUNCHER.md](docs/LAUNCHER.md).
5. **Список этапов работ**: [docs/ROADMAP.md](docs/ROADMAP.md). Честный статус готовности: [docs/STATUS.md](docs/STATUS.md).

Одной командой инструментарий сборки (проверки репозитория):

```bash
cd core
cargo test --workspace
cargo run -p doxaiz-xtask -- verify
```

Проверить бюджеты реального устройства (диагностика сохраняется из adb):

```bash
adb shell cat /proc/meminfo > meminfo.txt
adb shell am start -W -a android.intent.action.MAIN -c android.intent.category.HOME > coldstart.txt
adb shell dumpsys gfxinfo com.doxaiz.launcher > gfx.txt
adb shell dumpsys meminfo com.doxaiz.launcher > pss.txt
cargo run -p doxaiz-metrics -- meminfo meminfo.txt      # RAM ≥ 1,0 ГБ свободного, zram
cargo run -p doxaiz-metrics -- coldstart coldstart.txt  # холодный старт HOME ≤ 400 мс
cargo run -p doxaiz-metrics -- jank gfx.txt             # джанки кадров ≤ 5 %
cargo run -p doxaiz-metrics -- pss pss.txt              # PSS лаунчера ≤ 60 МБ
```

## Состав репозитория

```
docs/          документация: RESEARCH, ARCHITECTURE, BUILD, PERFORMANCE, SECURITY, LAUNCHER, ROADMAP, DEVICES, OTA, GSI, RUST-OSES, STATUS
manifest/      локальный манифест для дерева AOSP/LineageOS (исключения automotive/TV)
overlay/       вендорский overlay vendor/doxaiz: low-RAM свойства, prebuilt лаунчера, подпись, продукт doxaiz_gsi (GSI)
core/          Rust workspace: doxaiz-perf (low-RAM профиль), doxaiz-xtask (проверки),
               doxaiz-metrics (бюджет памяти: парсер meminfo + doxaiz-check)
scripts/       apply-overlay.sh, fetch-launcher-apk.sh, build.sh, preflight.sh, ota.sh, cuttlefish-run.sh, check-docs-links.py
assets/        логотип
.github/       CI: Rust-тесты, clippy (информативно), проверка ссылок, синтаксис скриптов, валидность XML
```

## Что уже готово и что нет (честно)

| Область | Состояние |
|---|---|
| Исследование, архитектура, low-RAM профиль | ✅ готово (этот релиз) |
| Вендорский overlay + интеграция лаунчера как prebuilt | ✅ готово (PRESIGNED; platform key — [docs/LAUNCHER.md](docs/LAUNCHER.md)) |
| Rust-инструментарий с тестами и CI | ✅ готово |
| Автопроверка бюджета памяти (`doxaiz-check`) | ✅ готово |
| Первый образ Cuttlefish с DoxaizOS | ⏳ не собран (нужен ПК; смотрите BUILD.md) |
| GSI-сборка для любого Treble-телефона | ⏳ не собран (нужен ПК; [docs/GSI.md](docs/GSI.md)); DSU-тест до прошивки обязателен |
| Сборка для реального устройства с 2 ГБ | ⏳ нет (официальный порт LineageOS; см. ROADMAP этап 5) |
| Чистая Rust-ОС с нуля (Afflictio/moss) | 🔭 исследовательский трек, не блокирует основную линию |

## FAQ

**Это «своё ядро с нуля»?** Нет. Для телефона с живыми драйверами и вашим лаунчером ядро с нуля на Rust сегодня проигрывает Linux+AOSP. Подробные аргументы: [docs/RESEARCH.md](docs/RESEARCH.md), §3.1.

**Куда ставить?** Три пути: (1) **GSI на любой Treble-телефон** — [docs/GSI.md](docs/GSI.md); (2) телефон с официальным портом LineageOS (2 ГБ — проверяйте [lineageos.org/devices](https://lineageos.org/devices/)); (3) Cuttlefish (разработка).

**Будет ли Google Play?** Нет, GMS в образе нет. Приложения — APK/F-Droid. Это осознанный выбор ([docs/SECURITY.md](docs/SECURITY.md)).

**Почему Rust?** AOSP с 2021 на Rust (Bluetooth, DNS, keystore, медиа); ядро Linux ≥ 6.12 имеет Rust Binder и production Rust-драйвер; новые компоненты Android пишутся на Rust по умолчанию. DoxaizOS продолжает эту линию: [docs/RESEARCH.md](docs/RESEARCH.md), §2.2.

## Лицензия

[MIT](LICENSE). База — AOSP/LineageOS (Apache-2.0 и др.), Doxaiz Launcher — MIT.
