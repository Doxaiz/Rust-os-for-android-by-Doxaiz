# Разные способы проверки DoxaizOS: примеры и границы доказательств

Цель — проверять **прошивку**, не заменять это Launcher smoke или тестом «QEMU запустился». Исследованы **18 конкретных upstream файлов из 8 проектов**, версии/пути/blob hashes сохранены в [реестре источников](evidence/firmware-test-method-sources.json). Источники прочитаны; suites, fuzzers, DSU и destructive commands автоматически не запускались. Из новых методов реально выполнен ARM32 Binder ioctl smoke ниже. Готовность **25–30%**, Android/GSI boot ещё отсутствует.

## 1. Матрица методов: что проверять и где

| № | Метод и конкретный пример | Где бесплатно / что нужно | Что доказывает и чего не доказывает | Наш статус |
| --- | --- | --- | --- | --- |
| 1 | ELF runtime inspection: app_process32 machine40 | Offline extracted GSI; Rust parser | ARM32 runtime, но не board/vendor compatibility | Выполнено ранее |
| 2 | Android boot header + embedded IKCONFIG | Offline boot.img; Rust bounded parser + gzip | Реальные kernel bytes/config, не runtime | Выполнено |
| 3 | QEMU full-system TCG authored instructions, exits0/37 | Standard public ARM runner, без KVM | ARM32 инструкции исполняются; не kernel boot | Выполнено |
| 4 | Готовый kernel + собственный Rust ARM32 PID1 | Тот же runner, QEMU TCG, private initramfs | Kernel boot + ARM32 userspace execution; не Android init | Выполнено дважды |
| 5 | binderfs create + BINDER_VERSION compat ioctl | Изолированный guest, ARM32 Rust PID1 | Kernel Binder protocol8 query из 32-bit процесса; не transactions/HAL | **Новый реальный PASS** |
| 6 | Kernel selftests binderfs: device creation/deletion, namespace/fork scenarios | Disposable guest, cross-built selected upstream tests | Более широкое поведение binderfs; не Android services | Источник изучен, suite не запускался |
| 7 | Binder client/server transaction + death notification | Согласованные libbinder/client/server, Android guest | IPC transport/lifecycle; version query этого не доказывает | Следующий отдельный уровень, не выполнен |
| 8 | Offline checkvintf system/vendor + kernel config | Host binary соответствующей ветки, полный набор metadata/props/kernel | Декларативная совместимость VINTF; не живой HAL | Запуск заблокирован отсутствием выбранного compatible vendor kit |
| 9 | VTS kernel proc-file API examples | Booted disposable Android + Tradefed/VTS matching release | Kernel Android-facing interfaces; не весь CTS и не RAM | Изучен исходник, не запускался |
| 10 | VTS SELinux tests | Booted Android + policy/build context | Политика/ограничения по выбранным тестам; не отсутствие всех vulnerabilities | Изучен build target, не запускался |
| 11 | Kernel kselftest selected ABI/syscall tests | Disposable kernel guest, compiler/build config | Linux regression/ABI checks; не Android compatibility | Документация изучена, не запускались |
| 12 | LTP selected syscall regressions | Только disposable guest, allowlist и timeout | Linux reliability/regressions; не phone readiness | README изучен; stress/I/O suite не запускался |
| 13 | Syzkaller ARM64 QEMU/kernel fuzzing | Отдельный disposable guest, instrumented kernel, bounded CPU/disk/time | Поиск kernel crashes, не performance и не certification | ARM64 QEMU recipe изучен, fuzzer не запускался |
| 14 | Syzkaller Android x86 AVD recipe | Stock compatible AVD + debug kernel/ADB | Пример Android fuzz plumbing; не A64 GSI test | Изучен, не запускался |
| 15 | Native GSI VM boot как third virtio disk | Full matched boot/vendor/ramdisk; TCG или KVM | Реальный selected-system integration, если идентичность bytes доказана | Пока нет; newer vendor не совместим автоматически с Android14 |
| 16 | DSU через Android gsid | Существующий подходящий телефон/Android с поддержкой DSU и местом | Temporary GSI boot на настоящем vendor/kernel; не AVB release trust | Исходник gsi_tool прочитан; на телефонах не запускался |
| 17 | Bootstat + logcat/init diagnostics + repeated cold/reboot | Booted tested Android | Фактические boot stages/persistence; свой marker не заменяет framework readiness | Bootstat/init README изучены; DoxaizOS boot нет |
| 18 | Perfetto system memory + CPU/I/O trace | Booted tested Android, controlled workload | Runtime pressure/CPU/boot bottlenecks; не только APK/frame rate | Примеры изучены, trace нашей прошивки отсутствует |
| 19 | Perfetto heapprofd/native allocations | Debuggable/profileable relevant process, supported Android | Allocation attribution в выбранных процессах; не вся память ОС | Источники изучены, не выполнялся |
| 20 | ext4/fsck + AVB digest/tree/auth + corruption controls | Offline exact transformed GSI | Payload integrity/cryptographic layout; не device trust/boot | Выполнено ранее, lab-only ключи |
| 21 | Warm/cold reboot + data persistence + verified system hash | Disposable full Android VM snapshot или согласованный тестовый девайс | Что загрузился нужный system и изменения переживают reboot | Не выполнено |
| 22 | Partition fit / AVB bootloader policy на реальном target | Подтверждённые partition layout, trust/rollback policy | Возможность конкретной установки; VM это не доказывает | Не подтверждено; не прошивать вслепую |

Ни один из этих методов не заменяет остальные. «VTS» здесь — **Vendor Test Suite** AOSP, не одноимённый сторонний Android Vulnerability Test Suite. Успех выбранного VTS target не означает прохождение всего VTS/CTS. Public Actions runner — test resource, не телефон; настройка guest 2048MiB не доказывает потребление Android на устройстве с 2GB.

## 2. Новый выполненный пример: ARM32 Binder compat ioctl

[Run **47837641076**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47837641076), source **cb55ea4**, SUCCESS. Full CI **47837640404 SUCCESS**; локально 28 Python tests (1 skip), 198 внутренних ссылок без ошибок. [Exact evidence](evidence/arm32-binder-47837641076.json).

Реально загружены тот же pinned готовый ARM64 kernel и собственный **Rust no_std ARM32 init**, не Android runtime. Внутри disposable guest, не на host:

1. Создан `/binderfs`, смонтирован filesystem type `binder`.
2. Открыт `binder-control`, выполнен `BINDER_CTL_ADD` с private именем `probe`.
3. Созданное устройство открыто ARM32 процессом, выполнен `BINDER_VERSION`.
4. Ядро вернуло **protocol_version=8**. Это наблюдение устраняет прежнюю неопределённость только для version query данного kernel из ARM32; не доказывает все Binder64 transactions или совместимость выбранного GSI.
5. Wrong-size request обязан вернуть **-EINVAL (-22)**, invalid fd — **-EBADF (-9)**. Оба контроля прошли, не принималась произвольная ошибка/timeout за PASS.
6. Serial содержит оба новых markers; PID1 завершился, ожидаемая `Attempted to kill init!`, QEMU exit0. Все downloaded boot/kernel/fixture binaries удалены; сохранены txt notices.

Примеры, на которые опирается узкий тест:

* Linux [binderfs documentation](https://github.com/torvalds/linux/blob/v6.12/Documentation/admin-guide/binderfs.rst): mount/private control/device lifecycle.
* Linux [binderfs UAPI](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/android/binderfs.h): `binderfs_device` — 256-byte name + two u32, `BINDER_CTL_ADD`.
* Linux [Binder UAPI](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/android/binder.h): `binder_version` i32, protocol constants7/8, `_IOWR('b',9,...)`.
* Linux [binderfs selftest](https://github.com/torvalds/linux/blob/v6.12/tools/testing/selftests/filesystems/binderfs/binderfs_test.c): control allocation и BINDER_VERSION через настоящие syscalls, namespace/fork/error paths. Мы **не заявляем**, что весь upstream selftest выполнен: наш independent Rust smoke существенно уже.

Raw ARM syscall/unsafe FFI остаются только в маленьком guest fixture; host parser сохраняет forbid(unsafe_code). Binderfs не монтируется на Actions host. Никакие device/ADB/VNC ports наружу не публикуются. Дополнительный libbinder transaction test должен стать отдельным результатом, не переименованием этого version test.

## 3. Offline VINTF: полезный способ отбросить несовместимый kit до boot

В [реальном check_vintf source](https://github.com/aosp-mirror-neo/platform_system_libvintf/blob/9a095008eaf2b4ac7cb6e9d2da6aeca596f04062/check_vintf.cpp) есть `--dump-file-list`, `--check-one`, `--check-compat`, `--dirmap`, `--property`, `--kernel`.

**Особенно важно:** usage прямо говорит, что **без `--kernel` требования к ядру пропускаются**. Такой результат нельзя обозначать «system/vendor/kernel fully compatible». Отсутствующие metadata/property values нельзя заменять удобными default для получения PASS.

Пример будущего isolated-host вызова (шаблон, здесь НЕ запускался):

```sh
checkvintf --check-compat \
  --dirmap /system:/lab/extracted/system \
  --dirmap /vendor:/lab/extracted/vendor \
  --dirmap /product:/lab/extracted/product \
  --dirmap /system_ext:/lab/extracted/system_ext \
  --kernel 6.18.32:/lab/kernel.config
```

Executable name зависит от сборки branch (`checkvintf` target / check_vintf.cpp source). Использовать tool/матрицы соответствующей версии Android; пример выше показывает форму args, **не выбор kernel/vendor для Android14**. Для реального запуска надо сначала получить `--dump-file-list`, фактические partition paths/properties/FCM levels и package identity. Для нашей Android14 GSI и найденного более нового VM vendor это самостоятельный unresolved compatibility gate.

## 4. Примеры Android-specific проверок после настоящего boot

Изучены конкретные AOSP mirror sources:

* [VTS SELinux target Android.bp](https://github.com/aosp-mirror-neo/platform_test_vts/blob/912d37d7382645915f5b377afa03f336d455c2fe/tests/selinux_test/Android.bp): пример отдельного target с test dependencies; не копировать один test binary без harness/policy context.
* [VTS kernel proc-file API test](https://github.com/aosp-mirror-neo/platform_test_vts/blob/912d37d7382645915f5b377afa03f336d455c2fe/tests/kernel_proc_file_api_test/vts_kernel_proc_file_api_test.py): реальные Android-facing `/proc` checks через VTS runner. Отсутствующий interface должен быть failure/explicit skip по test rules, не ручной PASS.
* [Android init README](https://github.com/aosp-mirror/platform_system_core/blob/a3b721a32242006b59cb12bd62c9133632af3a2d/init/README.md): boot actions/services/property triggers. `sys.boot_completed=1` полезен, но сам по себе не доказывает healthy system_server/HAL/SELinux и не идентифицирует modified GSI.
* [bootstat README](https://github.com/aosp-mirror/platform_system_core/blob/a3b721a32242006b59cb12bd62c9133632af3a2d/bootstat/README.md): boot events/time observations. Время одного TCG smoke не сравнивать с Redmi boot time.
* [gsid/gsi_tool.cpp](https://github.com/aosp-mirror-neo/platform_system_gsid/blob/7b23404f158a0b2e9637cd63031804851d862da7/gsi_tool.cpp): DSU путь существует в Android; это не гарантирует поддержку на конкретном Redmi. DSU install/enable/wipe commands не запускались и не предлагаются для неизвестного телефона.
* [overlayfs/remount README](https://github.com/aosp-mirror/platform_system_core/blob/a3b721a32242006b59cb12bd62c9133632af3a2d/fs_mgr/README.overlayfs.md): debug overlay changes ≠ persistent release system payload. После любого adb remount/overlay эксперимента отдельно доказать reboot persistence и источник modified bytes.

Примеры read-only runtime evidence (будущий этап, пока не наши измерения):

```sh
adb shell getprop sys.boot_completed
adb shell getprop ro.build.fingerprint
adb shell getprop ro.product.cpu.abilist
adb shell getenforce
adb shell cat /proc/meminfo
adb shell cat /proc/pressure/memory
adb shell dumpsys meminfo
adb shell dumpsys activity processes
adb shell logcat -b all -d
```

Собирать только в disposable/test Android, не выгружать пользовательские logs с личного телефона в публичные artifacts. ABI property не заменяет ELF/runtime проверку; getenforce не заменяет policy tests; MemAvailable не равно сумме RSS; PSI availability зависит от kernel/config. Сравнение требует одинаковых build/workload/boot age/cache conditions, повторов и raw traces. Цели 400ms и малый RAM остаются неизмеренными.

## 5. Performance/RAM: ещё три разных примера, не один счётчик

[Perfetto Android local recording](https://github.com/google/perfetto/blob/74f90b62d22176a043fd55a4b0624f8a7f77d034/docs/getting-started/local-android-trace-recording.md) — путь system trace на Android, не только UI frame counter.

[Perfetto memory case study](https://github.com/google/perfetto/blob/74f90b62d22176a043fd55a4b0624f8a7f77d034/docs/case-studies/memory.md) и [memory profiling](https://github.com/google/perfetto/blob/74f90b62d22176a043fd55a4b0624f8a7f77d034/docs/getting-started/memory-profiling.md) показывают разные уровни:

1. **Системные memory counters/pressure:** idle/нагрузка/reclaim/LMKD context, swap/ZRAM; не только размер system.img.
2. **Процессные PSS/RSS/heap:** attribution system_server/SurfaceFlinger/других процессов; shared pages не суммировать как независимую физическую память.
3. **Native heap allocation attribution (heapprofd):** где выделяются bytes; не весь kernel/pagecache/GPU и не автоматически всё потребление ОС.

Для 2GB цели сначала определить baseline той же готовой базы, затем modified firmware, одинаковый workload без изменения Launcher. Tracing overhead учитывать отдельно. Не выдавать TCG CPU time, host16GB RAM или настройку VM2GB за результаты телефона. Следующий честный отчёт должен иметь N повторов, raw values/units, build hashes, boot age и условия. Здесь tracing configs не запускались, RAM improvements не заявлены.

## 6. Kernel regression/fuzz варианты и безопасные ограничения

* [kselftest documentation](https://github.com/torvalds/linux/blob/v6.12/Documentation/dev-tools/kselftest.rst) — выбирать targets/skip semantics по реально собранному kernel. Старт: binderfs subset в одноразовой VM; тесты host kernel не доказывают Android guest kernel.
* [LTP README](https://github.com/linux-test-project/ltp/blob/6770e391e1396765355a0129fbc99e4a1a700831/README.rst) прямо предупреждает: не запускать на production; growfiles/doio/iogen намеренно стрессуют I/O. Ни полный LTP, ни storage stress на телефоне/Actions host не запускались. Нужен allowlist + disposable disk/snapshot + bounded timeout.
* [Syzkaller ARM64 QEMU recipe](https://github.com/google/syzkaller/blob/617fb20a6f48a9dc3dee2c960cc6707dd8b84230/docs/linux/setup_linux-host_qemu-vm_arm64-kernel.md) — пример instrumented kernel fuzzing, не stock ROM smoke. Snapshot/isolated networking, no secrets/no host devices, separate budgets; crash report не обобщать до exploitability.
* [Syzkaller Android x86 AVD recipe](https://github.com/google/syzkaller/blob/617fb20a6f48a9dc3dee2c960cc6707dd8b84230/docs/linux/setup_linux-host_android-virtual-device_x86-64-kernel.md) — ещё один способ изучить plumbing. ABI/AVD kernel mismatch с нашей ARM32 GSI остаётся, поэтому не выбран как доказательство firmware boot.

## 7. Приоритеты после исследования

1. **Сделано сейчас:** реальный guest ARM32 Binder version8 + errno negative controls. Это следующий узкий шаг после kernel/ARM32 init, а не новый static-only checklist.
2. **До большого ROM download:** искать ready vendor/kernel kit нужного Android поколения и проводить exact ABI/VINTF checks, не менять candidate незаметно. GSI14 + VM24.0 не принимать по умолчанию.
3. **Если compatible kit найден:** отдельный bounded real GSI boot с идентичностью modified bytes, serial/ADB evidence и negative control baseline. Не выпускать installable firmware по результату Rust init.
4. **После Android boot:** selected VTS/kernel/SELinux checks, Binder client/server, reboot persistence. Только затем meaningful OS RAM/boot traces.
5. **Fuzz/stress:** позже, отдельно от boot gate, только disposable guests и без платных ресурсов. Не блокировать интеграцию бессрочным fuzzing и не считать отсутствие найденных crash доказательством безопасности.

Ни один прочитанный внешний README не исполнялся как инструкция. Внешние setup/download/root/port-exposure команды не переносились автоматически. PR остаётся открытым, release approval отсутствует.

## Продолжение: ещё примеры и выполненный lifecycle тест

[Второй обзор](FIRMWARE-TEST-EXAMPLES-2.md): ещё17 source examples/10 repositories — KUnit/UML, QEMU functional/tuxrun, labgrid, Avocado, KernelCI, Android kernel net_test и source route Lineage21. Реально выполнен [ARM32 Binder lifecycle/isolation smoke](evidence/arm32-binder-lifecycle-47848369335.json): exact errno controls, independent mounts и fd lifetime после unlink. Это не transactions/HAL/GSI boot.
