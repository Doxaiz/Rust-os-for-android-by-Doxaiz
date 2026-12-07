# Ещё способы проверки: 17 примеров и сравнение тестовых сред

Продолжение [основной матрицы firmware tests](FIRMWARE-TEST-METHODS.md), а не её замена. Дополнительно изучены **17 source files из 10 repositories** (для крупных файлов — относящиеся к тестам/config/error-path фрагменты), pinned commit/blob [реестр](evidence/firmware-test-method-sources-2.json). Чтение исходников не означает выполнение их suites. Готовность **25–30%**: выбранная Android14 GSI ещё не загружена.

## 1. Конкретные новые примеры, а не просто названия инструментов

| № | Прочитанный пример | Что применимо к нашей проверке | Ограничение / статус |
| --- | --- | --- | --- |
| 1 | [KUnit wrapper][s1]: build/config/exec разделены, timeout и suite filters | Можно отдельно проверять kernel internals и сохранять TAP/raw result; выбирать небольшой subset | Нужен kernel с KUnit/test config; готовый production kernel не становится KUnit-enabled от установки Python tool. Не запускалось |
| 2 | [KUnit manual][s2]: встроенные tests запускаются при boot, module tests при load | Можно тестировать existing config на supported board/VM без wrapper | Документ предупреждает о стабильности/безопасности production. Не включать all-tests на пользовательском телефоне |
| 3 | [binderfs implementation][s3]: duplicate lookup→EEXIST, device lifecycle | Точная база для нового negative/lifetime smoke | Linux6.12 source reference не считается provenance нашего kernel6.18; результат проверяется runtime |
| 4 | [QEMU AArch64 virt functional test][s4]: pinned Asset hashes, TCG required, console success/failure patterns | Проверять boot по ожидаемому output и forbidden panic, а не только process exit | В нашем намеренно завершающемся PID1 fixture panic ожидается; для полного Android boot panic — FAIL. Upstream Linux/Alpine тест не запускался |
| 5 | [QEMU tuxrun baseline][s5]: known-good kernel + rootfs pairs | Отделить regression среды/QEMU от regression выбранного Android system | Buildroot/Linux rootfs не заменяет Android vendor, Binder framework или GSI. Внешние assets не скачивались |
| 6 | [labgrid qemu-run][s6]: target/driver/strategy transition | Explicit состояние off/boot/shell упрощает повторяемые reboot tests | Автоматизация не создаёт compatible boot image и не предоставляет бесплатно hardware |
| 7 | [labgrid local.yaml][s7]: QEMUDriver + ShellDriver + SSHDriver | Пример separate console readiness и network readiness | Сам пример i386/pc/KVM/root shell, **не ARM Android config**. Не переносились host network/SSH настройки |
| 8 | [labgrid test_qemu_networking][s8]: shell command и SSH command — разные tests | Помечать отдельно guest alive / console / service reachability | `true` по SSH не доказывает system_server/HAL/selected GSI identity |
| 9 | [Avocado timeouttest][s9]: timeout3, sleep5 | Нужен тест самого timeout/runner, чтобы зависание не стало PASS/skip | Example специально fails timeout; suite не запускался. Наш QEMU timeout124 уже считается fail |
| 10 | [Avocado failtest][s10]: явный self.fail | Проверить, что harness реально передаёт failure в CI | Наличие такого source example не означает, что наш harness протестирован Avocado |
| 11 | [KernelCI core README][s11] | Отделить API/pipeline/test-definition orchestration от самих tests | Открытый проект не обещает нам свободный ARM/device slot, quota/access не проверены |
| 12 | [KernelCI jobs.yaml][s12]: boot, NFS boot, ARM64 kselftest/LTP job fragments | Составлять отдельные boot/regression jobs вместо одного зелёного агрегата | Jobs могут требовать lab infrastructure, scheduler, artifacts и network. Не отправлялись задания в чужие labs |
| 13 | [Android kernel net_test README][s13]: UML process + read-only Debian rootfs, test из init | Быстрый альтернативный цикл networking regression без полного Android | Это UML/x86/Linux userspace, host bridging/tap side effects; не ARM32-on-ARM64 proof. Не запускался |
| 14 | [Lineage virtio ARM64 lineage-21 BoardConfig][s14] | Найден source route ближе к Android14 с **TARGET_2ND_ARCH=arm** | Исходники не ready VM image; ни наличие branch, ни ABI declaration не доказывают boot нашей GSI |
| 15 | [Lineage21 virtio-common BoardConfig][s15] | Пример связки GRUB, bootconfig, fstab, vendor ramdisk/modules | Видно, почему одного Image мало: нужны согласованные .ko/vendor_boot/fstab. Не смешивать modules разных kernel |
| 16 | [Lineage21 virt-common BoardConfig][s16]: PRODUCT_IS_GO/MALLOC_SVELTE conditions | Конкретный будущий ready-base low-RAM configuration lead | Flag в source не измерение экономии и не доказательство, что downloaded ROM собран с ним. Ничего не включалось вслепую |
| 17 | [Binder driver BINDER_VERSION error path][s17] | Invalid userspace pointer здесь возвращает **EINVAL**, не универсальный EFAULT | Это обнаружило ошибку ожидания в новом тесте. Нужны exact driver contract + runtime, не удобный expected errno |

## 2. Не все тестовые среды отвечают на один вопрос

| Среда | Где её использовать | Что нельзя заявлять по результату |
| --- | --- | --- |
| Host-only parser / unit tests | Corrupt headers, bounds, duplicate config, artifact identity | Что гостевое ядро/Android загрузились |
| KUnit под UML | Быстрые internal Linux tests без KVM | ARM instruction/ABI correctness и device-driver behaviour конкретной платы |
| KUnit под QEMU ARM | Kernel internals на ARM model + exact test config | Что tested debug/test kernel идентичен release kernel |
| Готовый kernel + собственный Rust init (наш текущий) | Compat syscalls/Binder UAPI, narrow lifecycle/error-path tests | Android framework/HAL/vendor/system integration |
| QEMU known-good Linux kernel/rootfs | Проверка emulator environment, virtio devices и regression baseline | Готовность Android/GSI, даже если Linux login работает |
| Android full VM с matched vendor | Android boot, Binder client/server, VINTF/VTS, reboot | Partition fit/AVB policy/модем/камера/энергопотребление телефона |
| DSU / real device lab | GSI на actual kernel/vendor, hardware services | Release trust без ключей/rollback policy, безопасность прошивки на всех телефонах |
| LAVA/KernelCI/labgrid-style orchestration | Повторяемые power/boot/test transitions и отчёты | Доступность бесплатных физических устройств или успешность tests только из-за установки framework |

LAVA упомянута как integration route в прочитанном KernelCI README. Прямой authoritative LAVA source в этом проходе **не проверен** (GitHub lookup `lava/lava` дал404), поэтому LAVA deployment recipes не приводятся и доступ к lab не заявляется. Это не утверждение, что LAVA недоступна вообще. Сторонние GitHub forks не выдаются за официальный ресурс.

## 3. Что удалось найти для Android14 ready-kit route

Проверен список branches `LineageOS/android_device_virt_virtio_arm64`: **lineage-20, lineage-21, lineage-22.*, lineage-23.*, lineage-24.0**. Для lineage-21 прочитаны три chained BoardConfig. Это более подходящее направление source archaeology, чем неподтверждённая подстановка Android14 system в найденную VM24.0.

В source явно есть ARM64 primary + ARM second arch; common files задают GRUB, bootconfig/hardware=virtio, partition_map, fstab generation, vendor modules/ramdisk. **Нужен согласованный полный комплект**, а не копирование этих makefiles поверх произвольной GSI. Debug `verifiedbootstate=orange` из source не означает production trust и не применяется к устройству.

Проверены GitHub releases двух device repositories (ARM64 и virtio-common): API вернул **0**. У jqssun/android-lineage-qemu page2 пустая, на просмотренной page1 самый старый release2025.10.11; готового Lineage21 kit в этом просмотренном списке не установлено. Это ограниченный поиск **не доказывает**, что таких builds нигде нет. `utmapp/vm-downloads` в просмотренном списке даёт Android **x86**4.4/9.0/2.2, не подходящий A64 Android14 kit; скачивать их для нашего boot proof бессмысленно.

Отдельный build lineage21 device tree — запасной путь, а не уже выполненная сборка и не обещание уложиться в free runner disk/time. Ни многогигабайтный repo sync, ни paid build farm, ни source build Android здесь не запускались. Приоритет остаётся **reuse готовой базы**, поиск archived/artifact-compatible kit и offline VINTF до большого boot-эксперимента.

## 4. Почему точные отрицательные контроли важнее дополнительных зелёных галочек

Новый lifecycle test сначала ожидал EFAULT для null-pointer BINDER_VERSION. Это предположение оказалось неверным: reference driver использует put_user и возвращает **EINVAL** в этом branch. Два первых прогона не принимаются за PASS. Исправлять надо конкретное ожидание на основе source/runtime, **не** разрешать «любой ненулевой errno». Из-за недоступности artifact/log blob через sandbox добавлен bounded notice с guest markers; full serial остаётся небольшим txt artifact.

Для полноценного Android будущий harness должен отличать:

* success marker от простого Linux banner;
* ожидаемую panic узкого PID1-exit fixture от **недопустимой panic Android boot**;
* timeout/fail/crash от explicit skip unsupported config;
* matched build hashes от «тот же filename»;
* VINTF metadata pass от реально работающего HAL;
* baseline VM boot от загрузки именно modified GSI.

Raw source files/scripts/examples не исполнялись автоматически. Новые собственные runtime checks — Rust, Linux/QEMU используются готовые. Платных ресурсов и device changes нет.

## 5. Реальный результат нового Rust Binder lifecycle smoke

[Run **47848369335**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47848369335), source **39281fb**, **SUCCESS**. [Evidence с exact notices и предыдущими failures](evidence/arm32-binder-lifecycle-47848369335.json). Full CI **47848369124 SUCCESS**. В disposable QEMU TCG guest реально выполнено ARM32 Rust PID1:

| Сценарий | Наблюдаемый обязательный результат |
| --- | --- |
| Null pointer BINDER_VERSION | **-EINVAL (-22)** |
| Повторный BINDER_CTL_ADD с тем же именем в первом mount | **-EEXIST (-17)** |
| До создания устройства во втором mount | open→**-ENOENT (-2)** |
| То же имя в отдельном втором mount | create/open успешно; BINDER_VERSION→**8** |
| unlink устройства первого mount | success |
| Новый open по удалённому имени | **-ENOENT (-2)** |
| ioctl ранее открытого fd после unlink | success, protocol**8** |
| Устройство во втором mount после удаления в первом | всё ещё openable |

Это **изоляция экземпляров binderfs**, не Linux namespaces, не SELinux и не process/client/server isolation test. fd остаются только в краткоживущем guest и закрываются при exit PID1. Mount/binder-control не трогают host. Network disabled. Ожидаемая PID1-exit panic по-прежнему часть этого узкого fixture, а не healthy Android boot. Binder transactions/HAL/GSI/RAM не проверены.

Новый PASS не отменяет предыдущие failures47847884611/47848135469. Bounded guest markers теперь доступны через API notice, когда sandbox не получает serial artifact из внешнего blob storage. Доступ к logs/artifacts blocked не выдавался за отсутствие ошибки.

## 6. Практический порядок после этого исследования

1. Зафиксировать отдельный runtime result нового Binder lifecycle/isolation smoke; не переименовывать его в Android compatibility.
2. Продолжать искать lineage21/Android14 compatible ready vendor/boot kit; full matched artifact set и hashes важнее числа похожих repositories.
3. При найденном kit: offline VINTF с kernel requirements → bounded full Android/GSI boot → Binder client/server/HAL/SELinux → reboot persistence.
4. KUnit/LTP/fuzz/lab orchestration добавлять по конкретной задаче, не тратить free resources на всю матрицу до первого GSI boot.
5. OS RAM/performance сравнивать только после Android runtime, на одной базе/нагрузке; Go/svelte flag в исходниках — гипотеза для эксперимента, не готовая экономия памяти.

[s1]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/Documentation/dev-tools/kunit/run_wrapper.rst
[s2]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/Documentation/dev-tools/kunit/run_manual.rst
[s3]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/drivers/android/binderfs.c
[s4]: https://github.com/qemu/qemu/blob/ae35f033b874c627d81d51070187fbf55f0bf1a7/tests/functional/test_aarch64_virt.py
[s5]: https://github.com/qemu/qemu/blob/ae35f033b874c627d81d51070187fbf55f0bf1a7/tests/functional/test_aarch64_tuxrun.py
[s6]: https://github.com/labgrid-project/labgrid/blob/a7e6265b85cad23609e0ffa74abe564e6eddee13/examples/qemu-run.py
[s7]: https://github.com/labgrid-project/labgrid/blob/a7e6265b85cad23609e0ffa74abe564e6eddee13/examples/qemu-networking/local.yaml
[s8]: https://github.com/labgrid-project/labgrid/blob/a7e6265b85cad23609e0ffa74abe564e6eddee13/examples/qemu-networking/test_qemu_networking.py
[s9]: https://github.com/avocado-framework/avocado/blob/2d2ee03539e8c03df9e56eb3e6cf967ac5cb77ca/examples/tests/timeouttest.py
[s10]: https://github.com/avocado-framework/avocado/blob/2d2ee03539e8c03df9e56eb3e6cf967ac5cb77ca/examples/tests/failtest.py
[s11]: https://github.com/kernelci/kernelci-core/blob/0e739e82026f2198b1d5570bf788208fd6062f45/README.md
[s12]: https://github.com/kernelci/kernelci-pipeline/blob/baded219e4b23c9569ef6174dc85beb7c552922d/config/jobs.yaml
[s13]: https://github.com/aosp-mirror-neo/kernel_tests/blob/4326bc130d4b15ebdcb0776e3a4a2d90376a6562/net/test/README
[s14]: https://github.com/LineageOS/android_device_virt_virtio_arm64/blob/a7e118a5933650fc419c83d856913bfb0d86b9b0/BoardConfig.mk
[s15]: https://github.com/LineageOS/android_device_virt_virtio-common/blob/59e863b0c9536e210e16c74c62b5fe1422ac6209/BoardConfigCommon.mk
[s16]: https://github.com/LineageOS/android_device_virt_virt-common/blob/8e88f2efbf6cb64bb2dcc6b7d9936180def81fe2/BoardConfigVirtCommon.mk
[s17]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/drivers/android/binder.c
