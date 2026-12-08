# Реальный Android init из готового recovery: граница boot-маршрута

## Зачем отдельный тест

Предыдущие kernel tests исполняли наш собственный Rust ARM32 PID1. Они не доказывали, что kernel/QEMU вообще доведут **оригинальный Android init** до второй стадии. Новый небольшой эксперимент использует original recovery image из того же ready Lineage virtio release, не заменяя её Android runtime на fixture. **Это не наша Android14 GSI, не modified DoxaizOS и не полная загрузка recovery.**

Готовность **25–30%**. Доказательства: [точные API notices двух прогонов и исправление ложного детектора](evidence/recovery-boundary-48060472976.json).

## Входные bytes и изоляция

* GitHub release `jqssun/android-lineage-qemu` **v2026.10.20**, `recovery_arm64only.img`, **63913984 bytes**.
* SHA256 **973ca1856da166370163402b57992fd91ea81aff5dd59efc34bf1c707db741fb**, размер и hash проверены перед парсингом/запуском.
* Rust parser проверяет boot v3/v4, bounded kernel/ramdisk slices и page-aligned ramdisk offset. Добавлен четвёртый unit test: alignment/truncation/zero size. Ramdisk **не распаковывается и не исполняется на host**; QEMU передаётся оригинальный compressed payload.
* Free standard public `ubuntu-24.04-arm`; QEMU TCG virt/gic3/max/2CPU/2048MiB. Network/disks/display/monitor/semihosting/host device passthrough отсутствуют. Не устанавливается на телефон, не используется реальный userdata.
* Timeout **90 seconds**; cleanup binary inputs на любом исходе, artifacts только txt. Publisher digest не означает device trust/attestation verification.

## A. Baseline без BTI workaround

[Run **48060284790**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/48060284790), source8ff3fb4:

```text
Kernel panic - not syncing: Oops - BTI: Fatal exception
qemu_exit=0
```

**Это guest failure**, не boot success, несмотря на exit0 QEMU (`-no-reboot`, `panic=-1`). Workflow зелёный только как completed observation; все поля boot approval/framework=false.

Найдена и исправлена ошибка host log classifier: substring `init:` принимал kernel `auto-init:`/`srcu_init:` за Android init. Поэтому baseline поле `android_init_log_seen=true` **недостоверно, отозвано**; в сохранённых строках нет подтверждённого Android init. Следующий revision использует token regex `(?:^|\s)init:\s` с positive/negative controls. Сырой notice сохранён, история не переписана под успех.

## B. Lab-only arm64.nobti диагностический прогон

В ранее прочитанном upstream build.sh (`3212f122b008b61712fe9b40894dc73d1b069f77`) автор добавляет `arm64.nobti` в kernel command line. Это **отключение userspace BTI enforcement**, а не бесплатная оптимизация и не рекомендованная release-настройка. Здесь применено только к disposable guest для изоляции причины early crash. Нельзя считать resulting configuration безопасной production baseline или включать этот параметр в телефонную прошивку без отдельного решения.

[Run **48060472976**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/48060472976), sourcea1a6da3, observation SUCCESS:

```text
init: DM_DEV_STATUS failed for system_ext: Bad file descriptor
init: Could not update logical partition
init: DM_DEV_STATUS failed for product: Bad file descriptor
init: init second stage started!
init: processing action (init) from (/system/etc/init/hw/init.rc:13)
init: starting service 'servicemanager'...
qemu_exit=124
```

**Подтверждено:** настоящее init этого recovery доходит до second stage и **пытается** запустить servicemanager. Строка `starting service` не доказывает, что процесс остался жив, IPC работает или Android framework запущен. Ошибки logical partitions согласуются с намеренно отсутствующими дисками, но не доказывают, что это единственное препятствие.

**Результат — timeout, не boot PASS.** Observation workflow допускает0/124 только как ожидаемые формы остановки диагностического опыта; unexpected emulator crash status не допускается. `android_framework_boot_verified=false`, `recovery_ui_verified=false`, `boot_approved=false`. Никакая наша GSI/system/vendor не была подключена. При будущем настоящем GSI boot timeout124 должен быть FAIL; этот observation job нельзя использовать как release/boot gate.

## Что изменилось в маршруте

До этого было доказано kernel + own ARM32 init; теперь оригинальный ready recovery даёт Android init second-stage evidence. Значит можно исследовать реальные Android mount/boot prerequisites, а не только Linux UAPI. Но:

1. Recovery userspace arm64only **не совпадает** с ARM32 Android14 GSI.
2. Без соответствующих vendor_boot/vendor/super/bootconfig модулей и layout нельзя переносить результат на system boot.
3. BTI workaround — отдельное ограничение окружения/комплекта, не доказанная release-compatible configuration. Сравнение без workaround было failure; root cause в конкретных kernel/userspace binary details ещё не установлен.
4. Ни расход RAM Android, ни скорость Redmi по TCG timestamps/2GiB VM settings не измерены.
5. Следующий useful step — coherent ready disk/layout и VINTF compatibility, не многократное повторение kernel-only smoke.

## Ещё проверенные ready-kit leads

* [pokon548/lineageos-virtio-builder workflow](https://github.com/pokon548/lineageos-virtio-builder/blob/bcab662d729dcc871d193c6aeec19e9b1890939d/.github/workflows/build.yml): прочитан, **не выполнялся**. Несмотря на Actions wrapper, deployment использует внешний Alice API token, instance product/plan/lifetime; targets **virtio_x86_64**. Releases/actions runs в просмотренном API списке отсутствовали. Это не подтверждённый бесплатный ARM build resource, никаких instances/credentials requests не делалось.
* `nhansp/lineage_virtio_iso`: один просмотренный release `lineage-23.0`, asset `lineage-23.0-20251019-UNOFFICIAL-virtio_x86_64.iso`945457152 bytes. Это x86_64/Android newer, не A64 Android14; не скачивался.
* [me-cafebabe-aosp-mainline virtio_arm BoardConfig](https://github.com/me-cafebabe-aosp-mainline/android_device_virt_virtio_arm/blob/c3d628f150f82f8efaf11749245682eb0cc2ac68/BoardConfig.mk): **lineage-21**, ARM32 primary, `TARGET_USES_64_BIT_BINDER=true`, но `TARGET_KERNEL_ARCH=arm`, другой kernel profile. Product mk содержит Android14 eng/test-keys fingerprint. Это полезный source lead именно A64 ABI; API releases вернул0. Не считать готовым kit или автоматически сочетаемым с нашим ARM64 recovery/kernel. Build configs не выполнялись, eng/test-keys не принимаются как release security.

Новые собственные boot/config инструменты остаются Rust-first. Никакого OS rewrite, Launcher rewrite, платного provisioning, device flashing или merge PR.

Проверки regression: **48060286998 SUCCESS** —4Rust parser unit tests и прежний ARM32 Binder guest smoke после изменения parser; full CI **48060284808 SUCCESS**. Локально28Python tests(1skip),212внутренних ссылок без ошибок. Эти PASS не меняют timeout/ограничения Android recovery observation.
