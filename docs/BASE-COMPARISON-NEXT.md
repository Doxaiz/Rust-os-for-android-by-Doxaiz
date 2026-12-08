# Готовые базы после разрешения смены: сравнение и следующий boot experiment

Пользователь разрешил сравнение/смену базы, одновременно приоритетны **настоящий firmware boot и RAM**, нужен выбор компонентов при установке. [Принятые требования установки](INSTALL-CHOICES.md). Новая база не выбирается только по маленькому архиву, слову Go/Vanilla или возможности запустить x86.

## Раздельные роли: телефонная база и воспроизводимый VM baseline

| Вариант | Что известно реально | Преимущество для следующего шага | Почему не готовый выбор для телефона |
| --- | --- | --- | --- |
| AndyYan Lineage21 A64 Vanilla, текущий кандидат | Реально скачан/разобран/узко исправлен, AVB lab tested; ARM32 runtime | Лучше исследован payload, не теряем выполненные проверки | Device trust/vendor/partition/boot не подтверждены, public test key/debug/remote config blockers |
| Ponces AOSP14 ARM32 Binder64 Vanilla20240816 | GitHub release metadata + build script прочитаны, image не скачан | Ещё один готовый A64 system candidate, прямой GitHub artifact | Старый2024 artifact; актуальность security fixes неизвестна. Тот же unresolved matched boot/vendor blocker |
| Более новый Ponces AOSP16 Vanilla | В latest просмотрены только arm64 outputs | Возможная альтернатива для подтверждённого ARM64 target | Не тот userspace ABI что текущий ARM32 кандидат, phone ABI не подтверждён; не заменять скрытно |
| Ready Lineage virtio full VM24.0 x86_64 | Release содержит matched vda/vdb/EFI set; original ARM recovery уже дошёл init2 с lab workaround | Проверить полную готовую ОС в free KVM, не только init fixture; получить honest VM baseline | x86_64 не ARM32/Redmi, original VM не DoxaizOS; успех не докажет телефонный boot/скорость |
| Lineage21 virtio ARM/ARM64 device sources | Прочитаны board/dependencies, source-only route | Потенциально ближе к Android14 system/vendor generation | Нет найденного готового полного matched image set, full source build ещё не выполнялся |
| Android Go configs | Source branch содержит Go product identifiers и mini inheritance | Полезная гипотеза, как базовые продукты различают low-RAM состав | Config не готовая ROM, не runtime RAM measurement, не универсальный property toggle |

## Новый конкретный A64 alternative artifact

[Metadata evidence](evidence/alternative-aosp14-metadata.json). GitHub `ponces/treble_aosp`, release **v2024.08.16**:

`aosp-arm32_binder64-ab-vanilla-14.0-20240816.img.xz`, **621525760 compressed bytes**, API digest=null.

[Build script pinned android14](https://github.com/ponces/treble_aosp/blob/78db15252bc5e0dc88da4103707eb1e4826684b1/build.sh): `_a64`→`arm32_binder64`, `_bvN`→`vanilla`, lunch `userdebug`. [Release](https://github.com/ponces/treble_aosp/releases/tag/v2024.08.16) claims android-14.0.0_r55; эти notes не независимая проверка security patch или boot. Заявление notes о Play Integrity не принимается как наш результат/гарантия и не используется для bypass.

**Решение:** исторический comparison/control candidate, **не** безопасный daily-driver default. Замена на него не решает автоматически vendor, trust и OTA. Архив меньшего размера не доказывает меньшего RAM. Пока не скачивается ради ещё одного offline PASS: важнее full OS boot route.

## Android Go source lead

[common_mini_go_phone.mk](https://github.com/LineageOS/android_vendor_lineage/blob/85fbbf9a6601ca7af759aa0aa06d32f7a9800b36/config/common_mini_go_phone.mk) задаёт `PRODUCT_TYPE := go` и inherits mini config. Это не доказательство, что все memory knobs/пакеты правильно заданы, не набор props для произвольной GSI и не готовая оптимизированная система. Ничего не применялось вслепую.

## Новый полный VM boot experiment — отдельная ветвь доказательств

`.github/workflows/ready-vm-baseline.yml` получает **original full Lineage virtio x86_64** v2026.10.20, archive1198641966 bytes, SHA256**1402705616973efbbf52af800080ede13459128907be427f3ce2f31424fe1a35**.

Почему x86_64: в доступном free host есть KVM, можно проверить full matched ready OS без ARM TCG delay. Это **контроль готовой базы/boot plumbing**, не перенос результата на ARM GSI. Нынешний GSI не заменён, modified image не подключается.

Ограничения и механизм:

* ZIP не распаковывается extractall: только unique vda.qcow2/vdb.qcow2/efi_vars.fd, explicit host paths и size limits; symlinks/missing set/duplicates отвергаются. Четыре локальных unit tests проверяют только этот extraction code, не Android.
* Disk set запускается с transient snapshot writes; оригинальные input disks не патчатся. EFI variables format определяется qemu-img, не из расширения .fd; копия переводится в bounded raw для distro OVMF.
* Free standard ubuntu24.04; KVM required, без silent TCG fallback. ADB hostfwd **127.0.0.1:15555** внутри runner, guest networking restrict=on. Нет 0.0.0.0 ADB/VNC, secrets injection, shared directories или device passthrough.
* Первый full wait budget720s; следующий diagnostic repeat180s. PASS требует live ADB `sys.boot_completed=1` и x86_64 ABI identity; missing boot/timeout/QEMU error → **FAIL**, не observation success.
* После подтверждения boot collect read-only fingerprint/SDK/ABI/build type, meminfo, SELinux/service list/PSI results. Это one-shot diagnostic baseline, **не** RAM improvement/performance measurement/phone estimate. Failed queries не объявляются passed tests.
* По окончании QEMU terminated/waited, matched inputs/archive удалены always; сохраняются small txt/JSON diagnostics.

Python используется как host orchestration QEMU/ADB, как уже в лаборатории; новые Android runtime компоненты не переписываются на Python. Existing Rust payload/kernel tools сохраняются. Установщик/Launcher не переписывается ради этого теста.

Начальный run **48065162466 FAIL**: matched set extracted, QEMU exit1 до serial/Android. Notice не содержал QEMU stderr, root cause тогда неизвестен. Нельзя называть это boot. После него добавлены format detection/conversion EFI vars и bounded QEMU stderr, чтобы следующий отказ имел конкретную причину. Факт .fd storage qcow2 ещё должен быть подтверждён runtime, это не установленная причина первого FAIL.

**Готовность25–30%**. Новые source/metadata сравнения не увеличивают её сами по себе; пользовательская установка, verified GSI boot и RAM gain остаются открытыми.

## Результат full matched disk run

**48065509760 FAIL boot gate**, source5be517e. В отличие от первого run, QEMU оставался жив до cleanup. Реально подтверждён storage формат `efi_vars.fd`=**qcow2**, virtual540672 bytes (не raw по расширению). После конвертации serial содержит настоящий Android init и control messages **от pid653(system_server)**, то есть stock VM прошла дальше recovery-only init. Но за720s не получено подтверждение `sys.boot_completed=1` через ADB. Причина ADB failure в этом run ещё не записывалась; **это не доказательство**, что framework никогда не загрузился или что проблема именно в graphics/памяти.

`boot_completed=false`, измерения RAM не выполнялись, read-only meminfo не получен. Наличие system_server имени/процесса не означает healthy framework. Чтобы не повторять длительный black box, следующий diagnostic run ограничен180s и сохраняет connect/getprop stderr, adbd excerpts и отдельный признак system_server в serial. Gate остаётся строгим: без ADB property/identity PASS нет.

## Короткий diagnostic repeat: доступ к shell заблокирован, не «доказанный boot failure»

[**48068060908 FAIL boot gate**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/48068060908), source470ef3e. [Все3прогона с exact notices](evidence/ready-vm-48068060908.json).

* ADB connect exit0, `already connected to 127.0.0.1:15555`, но `shell getprop sys.boot_completed` exit1 **error: closed**.
* Serial показывает original init, system_server control messages и adbd start. В audit log контекст **u:r:adbd_tradeinmode:s0**, есть SELinux denial для mdnsd property.
* Прочитан [AOSP adbd tradeinmode.cpp](https://github.com/aosp-mirror-neo/platform_packages_modules_adb/blob/1cf2f017d312f73b3dc53bda85ef2610e35a80e9/daemon/tradeinmode.cpp): allowlist ограничивает shell commands, что **согласуется** с error closed. Это reference source, не проверенная exact provenance ROM; denial mdnsd не объявляется единственной причиной.
* В отличие от early QEMU exit1, Android здесь явно продвинулся до framework process evidence. Но `sys.boot_completed`, healthy services и UI **не подтверждены**. Нельзя назвать ни успешной полной загрузкой, ни доказанным невозможным boot.
* Процесс остановлен после180s, ADB/SELinux restrictions не обходились: никакого adb root, trade-in evaluation switch, permissive или отключения authentication. Userdata transient snapshots удалены.

**Следующий шаг:** локальный QEMU display/screenshot + состояние первоначальной настройки и штатный debugging path. Не увеличивать timeout и не менять базу вслепую только потому, что restricted shell не отдаёт property. После полноценного доступа — build identity и meminfo/PSI. До этого RAM данных нет. Full CI48068060979SUCCESS и32Python tests(1skip) — tests инструментария, не замена этому FAIL gate.
