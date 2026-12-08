# Boot-route выбранной A64 GSI: что реально доступно

## Подтверждённое ограничение текущего бесплатного стенда

[Run 47626481136](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47626481136), e249b1f, SUCCESS диагностики. Rust прочитал ELF header **реального `/system/bin/app_process32`** из pinned raw candidate, без исполнения файла. Результат: **ELF32, little-endian, e_machine=40 (ARM)**. Это повторное независимое подтверждение ранее считанного ABI, не новые характеристики телефона.

В `.github/workflows/firmware-reference.yml` используется конкретный target **aosp_cf_x86_64_only_phone-userdebug**, guest machine x86_64 (62), KVM на x86_64 host. Поэтому **прямая замена его system.img выбранной ARM GSI не является подходящим boot-тестом**. В этом target не заявлены ARM kernel/vendor или native-bridge для данного runtime; kernel/vendor compatibility не проверена. Совпадение ELF архитектуры тоже было бы лишь необходимой частью проверки, не достаточным boot PASS.

[Evidence](evidence/boot-target-47626481136.json). [Full CI 47626484483](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47626484483) SUCCESS с ELF32 ARM / ELF64 AArch64 / ELF64 x86_64 и malformed/truncated/endianness mismatch tests. Boot фактически **не запускался**, 2GB guest RAM ничего не говорит о совместимости CPU/ABI.

## Изученные upstream примеры

- [Закреплённый cuttlefish-runner action](https://github.com/marcprux/cuttlefish-runner/blob/3e65049fd8a2c2745eb41dca3431680be5d5ebbd/action.yml): target по умолчанию соответствует архитектуре host, а наш workflow явно выбирает x86_64_only. Action boot штатного CF не означает boot произвольной GSI.
- [QEMU Arm system emulator / Choosing a board](https://github.com/qemu/qemu/blob/v9.2.0/docs/system/target-arm.rst): ARM32 и ARM64 full-system emulation существуют, но board/kernel должны соответствовать. Нельзя просто передать MediaTek или generic Android system image как готовый bootable disk для произвольного `virt`.
- Тот же QEMU документ допускает filesystem reuse с другим подходящим kernel; это **отдельный порт boot/kernel/vendor**, не доказательство совместимости текущей GSI и не проверка Redmi hardware.

Не сделан вывод «ARM невозможно эмулировать». Сделан узкий вывод: **нынешний x86-only CF job не загружает выбранный ARM runtime напрямую**. ARM full-system QEMU (software emulation), ARM CF с подходящим host/guest и binder compatibility или реальный совместимый Android device остаются различными кандидатами, ни один здесь не объявлен проверенным/бесплатно доступным complete boot kit.

## Следующее решение, без подмены результата

| Маршрут | Что можно проверить | Что отсутствует |
| --- | --- | --- |
| Текущий x86_64 reference CF | Инфраструктура, lifecycle, тесты shared host tooling | Не выбранная A64 GSI |
| Подходящий ARM CF / QEMU kit | Реальную загрузку выбранного userspace при совместимом kernel/vendor | Проверенный готовый комплект kernel/vendor/ramdisk/host + ABI/binder compatibility и ресурсный тест |
| Отдельный x86_64 ready ROM для CI | Общую адаптацию/hardening, firmware lifecycle на другой архитектуре | Самостоятельный upstream artifact/provenance audit; не Redmi/A64 boot proof |
| Реальный Redmi 9A | Hardware-specific boot/модем/экран/камера/память | В этой сессии нет доступа; не заменять тест guessed public specs |

Приоритет исследования — получить **готовый совместимый ARM boot kit**, не писать OS/kernel с нуля. Если подходящего бесплатного комплекта нет, отдельный x86_64 аналог допустим лишь как дополнительная лаборатория с честной маркировкой архитектуры; он не заменит A64 acceptance.

Платные ресурсы не создавались; телефон/partition/vbmeta не менялись. Launcher не переписывался. Извлечённый ELF удалён после чтения, copies/keys удалены как раньше, diagnostic artifacts только small text. Готовность **25–30%**: ARM image boot, runtime hardening, vendor/device trust/partition fit и speed/RAM остаются открытыми.

## Поиск готового ARM kit и реальная проверка бесплатного ARM runner

### Проверенные кандидаты (исходники прочитаны, install scripts НЕ запускались)

| Источник | Что найдено | Почему ещё не boot kit нашей A64 GSI |
| --- | --- | --- |
| [google/android-cuttlefish README](https://github.com/google/android-cuttlefish/blob/89d418af4a76cdecfaa16e41b83ca02ea56c1424/README.md) | Официальные host utilities, Linux x86/arm64, пакеты host services | Host package не равен guest images; нужны согласованные kernel/vendor/ramdisk и runtime compatibility |
| [Ccccccccvvm/qemu-android-arm64 README](https://github.com/Ccccccccvvm/qemu-android-arm64/blob/f4a4f8d9df5fd0b96238b570a7e94fbafc7a065d/README.md) | Три engine: emulator/ranchu, QEMU virt, Cuttlefish; описаны host-daemon зависимости CF | Сторонний проект, заявления не воспроизведены. Основной сценарий native ARM64 + HVF/KVM, не доказательство ARM32-on-x86 TCG или binder64 GSI compatibility. Версии/датировки README не принимаются как независимо проверенные факты |
| [sickcodes/dock-droid](https://github.com/sickcodes/dock-droid/blob/6f9b9fb668a9e7d3c0fcbd5f5b608558a86d7d79/README.md) | Docker/QEMU/KVM Android-x86/BlissOS, ARM-app research, headless examples | ARM apps ≠ ARM full system GSI. Non-KVM путь помечен WIP. Примеры port exposure/X11/KVM host changes не переносились |
| [aarch64-android-emulator/aarch64-qemu](https://github.com/aarch64-android-emulator/aarch64-qemu) | Fork QEMU с generic README про full-system/userspace emulation | Не обнаружен в прочитанном README pinned готовый Android kernel/vendor/ramdisk комплект с нашей A64 совместимостью; не загружался и не собирался |
| [GitHub standard hosted runners](https://github.com/github/docs/blob/main/data/reusables/actions/supported-github-runners.md) | `ubuntu-24.04-arm` — стандартный ARM64 label; standard public-repo jobs описаны как free | Не означает наличие nested virtualization или успешную Android загрузку |

Поиск через GitHub repository search: `qemu android`, `android qemu arm64 gsi`, `android arm32 qemu`, `aarch64 android emulator`. Отсутствие результатов узкого поиска **не** доказывает отсутствие подходящего проекта вообще. Сторонние README — leads, не гарантии и не инструкции, которым автоматически доверяем. Скрипты setup/install/download из этих репозиториев не выполнялись.

### Реальный новый host experiment

Создан отдельный public-only workflow `.github/workflows/arm-host-probe.yml`, стандартный **ubuntu-24.04-arm**, timeout 8 min, read-only token. Одноразовый Rust `doxaiz-host-probe` без внешних зависимостей компилируется rustc, читает ограниченный `/proc/meminfo`, считает доступные CPU и только **открывает** `/dev/kvm` read/write, если он существует. Не делает ioctl/VM_CREATE, не устанавливает пакеты, не меняет host configuration и не запускает Android.

[Run **47628111329**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47628111329), source 9530f0a, **SUCCESS observation**:

| Наблюдение | Фактически |
| --- | --- |
| Architecture / OS | **aarch64 / linux** |
| Logical CPUs | **4** |
| MemTotal | **16324084 KiB** |
| `/dev/kvm` exists | **false** |
| Open read/write | **false**, errno **2** (не найден) |
| VM/Android boot | **не запускались** |
| ARM32 execution | **не проверена** |

[Evidence из API notice](evidence/arm-host-47628111329.json). Платные runner/облака не создавались. Успех workflow означает, что наблюдение выполнено; **KVM отсутствует в данном hosted run**. Не делается универсальный вывод о всех ARM хостах или будущих конфигурациях GitHub. Простое добавление `sudo`, создание `/dev/kvm` вручную или установка QEMU не докажут доступность hypervisor, поэтому не делались.

**Решение:** этот бесплатный ARM host пока годится для native ARM инструментов и потенциальных TCG-экспериментов, но **не подтверждён как KVM Android boot host**. Не скачивать гигабайты ARM CF images в надежде, что совпадения host architecture достаточно. Software TCG путь остаётся открытым, однако нужен согласованный готовый kernel/vendor kit и отдельный ограниченный runtime эксперимент; near-native RAM/latency measurement в TCG не заявлять. Настоящий modified A64 boot всё ещё отсутствует. Готовность **25–30%**.

## ARM32 TCG действительно исполняется без KVM — не Android boot

[Run **47628492925**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47628492925), source 4a7c947, **SUCCESS instruction smoke**. Бесплатный стандартный ARM64 runner, /dev/kvm снова отсутствует. Установлен distro QEMU **8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)**; без загрузки Android ROM и без изменения KVM settings.

Новый одноразовый Rust `doxaiz-tcg-probe` формирует **32 bytes собственного ARM A32 кода**, запускает `qemu-system-arm -accel tcg -machine virt -cpu cortex-a15` с 128 MiB guest memory и timeout20s, без display/serial/network. Два отдельных fixture задают SYS_EXIT_EXTENDED(0) и SYS_EXIT_EXTENDED(37). QEMU реально завершился **0 и 37 соответственно**. Ненулевой второй контроль не позволяет считать простое отсутствие ошибки запуска доказательством исполнения инструкций. Exit124/сигнал/другой status означают fail. Бинарные fixtures удалены, сохранены только .txt diagnostics.

[Evidence с обоими notices](evidence/arm32-tcg-47628492925.json). Это **положительное доказательство**, что ARM32 CPU full-system instruction execution через TCG работает в данной бесплатной среде без KVM. Это **не** Linux kernel boot, не boot A64 GSI, не binder64/userspace/vendor compatibility, не Android emulator ready kit, не speed/RAM measurement телефона. 128 MiB — память минимального bare-metal fixture, не потребление Android. Semihosting включён только для явно заданных собственных инструкций; недоверенный downloaded guest code не запускается с host semihosting.

Реализация Rust не зависит от Python/QEMU source packages для генерации guest; QEMU CPU translator — готовый distro tool, не переписывается. Код fixture имеет explicit little-endian layout unit test. Raw ARM load address задан для конкретного virt/Cortex-A15 profile, не используется как адрес запуска Android/MediaTek. Платные ресурсы не создавались.

### Ещё один найденный Android-TCG candidate: не принят без source/provenance

Проверен [Youlong Sandbox README на caa4717](https://github.com/liu56646/youlong-sandbox/blob/caa4717f5be7301bee171fae9a1f0b9358377eee/README.md) и GitHub release asset metadata. README заявляет Android-on-Android AOSP QEMU/ranchu, pure TCG, arm64-v8a host, рекомендует 6GB+ и описывает длительный initial boot. Это **утверждения стороннего автора, не измерения у нас**. В release v0.1.0 найдены `p11_arm64.zip` (518585930 bytes) и `p13_arm64.zip` (612943887 bytes), но recursive tree pinned commit содержит **только README.md**, не исходники заявленного custom QEMU/launcher/config. APK и guest archives **не скачивались и не запускались**, proxy URL из README не использовался.

Причина не использовать как готовый проверенный kit: отсутствует рассмотренный auditable host launch/config source, provenance/подпись бинарных guest assets не подтверждены, ARM64 guest ≠ наша ARM32 binder64 GSI, переносимость Android-host binary на Ubuntu неизвестна. Наличие release asset не доказывает boot/совместимость. Это lead для будущего статического изучения, не основание устанавливать неизвестный sandbox или исполнять его бинарники на runner.

Официальная [QEMU TCG architecture table](https://github.com/qemu/qemu/blob/v9.2.0/docs/about/emulation.rst) подтверждает поддержку ARM system emulation, но подходящий Android board/kernel/vendor остаётся отдельным условием. **Теперь host/TCG feasibility подтверждена; следующий blocker — готовый воспроизводимый Android kernel/ramdisk/vendor комплект**, а не отсутствие ARM hardware acceleration. Готовность **25–30%**.

Full CI **47628492879 SUCCESS**, включая Rust workspace tests нового probe. Успех отдельного штатного Emulator/Launcher job в этом CI не считается boot выбранной GSI.

## Готовый Lineage virtio kernel + собственный ARM32 Rust init: реальная загрузка

Новый существенно более подходящий ready-kit lead: [jqssun/android-lineage-qemu](https://github.com/jqssun/android-lineage-qemu/blob/3212f122b008b61712fe9b40894dc73d1b069f77/README.md). README содержит полные VM images, прямой QEMU/TCG launch и GSI-as-third-virtio-drive recipe. Это **инструкция upstream, не наш результат GSI boot**. Прочитаны build.sh/common.sh; они не выполнялись. Не переносились upstream hostfwd на 0.0.0.0, permissive SELinux или bypass signature recipes.

API latest releases вернул также публикации с датами после локальной даты исследования 2026-11-23. Они **не использовались** как текущие артефакты. Выбран именованный исторический **v2026.10.20**, API published_at 2026-10-20T04:18:06Z, asset `boot_arm64only.img`, 49070080 bytes, SHA256 **ae59e9a19c68b693b6119975a4ebdaa042f67a00c179c2a1e90913d3bd40c6c2**. Digest совпал с pinned value перед парсингом/загрузкой. Это защищает конкретность входных bytes, не подтверждает добросовестность publisher или device trust. Attestation claim из README не считается проверенной нами attestation.

### Static probe (Rust)

Новый `doxaiz-kernel-kit-probe`: bounded <=64MiB Android boot v3/v4 parser, checks magic/header size/kernel bounds/uncompressed ARM64 Image magic. Embedded config извлекается по единственным IKCFG_ST/IKCFG_ED, gzip input<=1MiB/output<=1MiB/time<=10s, exact flag parser refuses duplicates. Optional create_new kernel output используется только в lab. Unit tests: truncated header/layout, ambiguous/missing config markers, exact flags/duplicates.

Первый [static run 47629228118](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47629228118) SUCCESS: header4, kernel47606272 bytes, decoded config239229 bytes. **CONFIG_COMPAT=y**, ARM64/BinderIPC/BinderFS/virtio/virtio-blk/virtio-pci/ext4/SELinux=y. `CONFIG_ANDROID_BINDER_IPC_32BIT` отсутствует в decoded config: вывод **unknown**, не предположение о binder ABI. Сам по себе CONFIG_COMPAT=y недостаточен для Android32/GSI.

### Runtime kernel/ARM32 init experiment

[Run **47629371302**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47629371302), source **ba6dd55**, **SUCCESS kernel/init experiment**. [Evidence: exact API notices](evidence/arm-kernel-rust-init-47629371302.json).

* Готовый kernel из pinned boot image, **6.18.32-4k-g604b22fb250f**, реально загружен QEMU `virt,gic-version=3`, CPU max, **TCG**,2CPU/2048MiB, без guest network, display/monitor/semihosting. Оригинальный Android ramdisk не использовался.
* Собственный `arm32_init_fixture.rs` — Rust no_std, target `armv7a-none-eabi`, Linux ARM EABI write/exit syscalls. До запуска fixture проверен как ELF32/little-endian/machine40. Упакован в минимальный newc initramfs как `/init`; packaging orchestration Python, runtime component Rust, без libc/framework/Launcher.
* В реальном serial появились Linux banner и **DOXAIZ_ARM32_RUST_INIT_EXECUTED_NOT_ANDROID**. После write fixture завершает PID1. Поэтому **`Attempted to kill init!` — ожидаемая kernel panic этого узкого smoke**, не утверждение нормального работающего init/Android.
* QEMU наблюдаемый exit **0** (`panic=-1`, `-no-reboot`), **не timeout124**. Успех требует одновременно banner+marker+expected panic+exit0. Один лишь kernel banner или exit0 не PASS.
* Удалены downloaded boot/kernel/init/initramfs даже при fail; artifacts только txt. Ошибочный промежуточный workflow 47629356601 не выполнил эксперимент (YAML indentation), исправлен до указанного PASS. Sandbox local binary download blocked на redirect release-assets, поэтому bytes читались/проверялись hosted runner, не выдумывались локальные результаты.

**Что изменилось:** теперь есть готовое пригодное для kernel experiments ядро и реальное доказательство ARM32 userspace execution под ним. Название `arm64only` относится к Android userspace конкретного VM product, **не доказывает CONFIG_COMPAT=n в kernel**. В [virtio_arm64 BoardConfig](https://github.com/LineageOS/android_device_virt_virtio_arm64/blob/3346a2fb77da6c8a2728cca8313530ba74de3798/BoardConfig.mk) определён second arch ARM; [virtio_arm64only override](https://github.com/LineageOS/android_device_virt_virtio_arm64only/blob/05609653c67fe93de3a7f0e115a1680355c9a8e5/BoardConfig.mk) обнуляет second arch. Это source leads на lineage-23.2, не доказательство точной сборочной provenance release24.0.

**Что НЕ изменилось:** Android init/framework, vendor image, Binder ABI и actual A64 GSI boot ещё не проверены; собственный Rust fixture не заменяет Android. Upstream README рекомендует GSI **равной или более новой Android version**. Наша Android14 GSI старее VM Lineage24.0: нельзя просто подставить system.img, сославшись только на успешный ARM32 init. Потребуется older-compatible vendor/boot route либо отдельный candidate-base decision с новыми проверками. Не менять candidate незаметно и не считать новую штатную VM улучшенной DoxaizOS. TCG wall-clock/2048MiB guest setting не phone RAM/latency measurement. Готовность остаётся **25–30%** до Android/GSI runtime proof.

Повтор **47629734782 SUCCESS**, source e861e27: перед parse/boot явно выполнены **3 rustc unit-теста** нового parser, затем повторены static config и runtime kernel/ARM32 init с теми же критериями PASS. Exact notices сохранены в evidence выше. Полный workspace CI проверяется отдельно; результаты штатного Emulator/Launcher не подменяют этот kernel smoke или GSI boot.

## Следующий выполненный kernel-interface тест

**47837641076 SUCCESS:** ARM32 Rust init реально смонтировал private binderfs, создал Binder device и выполнил BINDER_VERSION, получив **8**. Неверный размер ioctl→EINVAL22, invalid fd→EBADF9. [Evidence](evidence/arm32-binder-47837641076.json). Это не Binder transactions/HAL/GSI compatibility. [Расширенное исследование: 22 метода, 18 источников/8 проектов](FIRMWARE-TEST-METHODS.md), включая VINTF/DSU/VTS/kselftest/LTP/syzkaller/Perfetto/bootstat и причины не запускать их вслепую. Готовность25–30%.

## Дополнительный route search и guest regression result

Найден lineage-21 source route virtio ARM64+ARM secondary с matching chained board configs, но не ready image. [Подробно:17 source examples и ограничения альтернативных сред](FIRMWARE-TEST-EXAMPLES-2.md). **47848369335 SUCCESS**: guest Rust ARM32 Binder lifecycle/independent mount/unlink semantics с exact errno controls. [Evidence](evidence/arm32-binder-lifecycle-47848369335.json). Это не Android boot; failed preliminary errno expectation сохранён явно.

## Original Android init boundary experiment

[Новый recovery route](READY-RECOVERY-BOUNDARY.md): original ready recovery в QEMU TCG с lab-only arm64.nobti дошёл до настоящего Android init second stage/attempt servicemanager, **timeout124, не boot PASS**. Без workaround BTI panic, initial log classifier false positive отозван. [Exact evidence](evidence/recovery-boundary-48060472976.json). Наша GSI не подключалась. Дополнительно исключён внешний cloud x86 builder и найден source-only A64 lineage21 profile.
