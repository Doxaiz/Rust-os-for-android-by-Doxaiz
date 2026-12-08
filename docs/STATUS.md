## Уточнённый scope: выбор готовой базы, boot+RAM и настраиваемая установка

Приняты решения пользователя: можно сравнить/выбрать другую базу, одновременно нужны real firmware boot и измеримая RAM экономия; поддерживаемые компоненты/профили выбирать при установке. [Сравнение](BASE-COMPARISON-NEXT.md), [требования установки](INSTALL-CHOICES.md). Новый complete-original-VM experiment запускается отдельно от ARM GSI evidence; три попытки complete original Lineage x86_64 VM дошли до original init/system_server log evidence, но boot gate FAIL: ADB shell `error: closed`, adbd_tradeinmode observed. [Evidence](evidence/ready-vm-48068060908.json). Это не доказанный полный boot и не ARM GSI; RAM не получен. Следующий шаг — UI/setup/debugging path, без ослабления SELinux/ADB. **25–30%**.

## Original Android recovery boundary: реальный second-stage init, не GSI boot

**48060472976 observation SUCCESS, guest TIMEOUT124**: pinned ready recovery + TCG + lab-only arm64.nobti дал настоящий `init second stage started!` и попытку старта servicemanager. Без disks/GSI/vendor; framework/recovery UI не подтверждены. Baseline48060284790 упал BTI; его init classifier false positive от auto-init отозван и исправлен. [Маршрут/риски](READY-RECOVERY-BOUNDARY.md), [evidence](evidence/recovery-boundary-48060472976.json). Rust bounded ramdisk extraction +4tests. Это другой ARM64 recovery, не наша ARM32 Android14 прошивка. **25–30%**.

## Дополнительные примеры и Binder lifecycle runtime

[Новый обзор17 source examples/10 repositories](FIRMWARE-TEST-EXAMPLES-2.md): KUnit/UML/QEMU/Avocado/labgrid/KernelCI/Android net_test, Lineage21 virtio source route. **47848369335 SUCCESS**, source39281fb: ARM32 Rust guest подтвердил exact EINVAL/EEXIST/ENOENT, independent binderfs instances, fd version8 после unlink и unaffected second device. [Evidence](evidence/arm32-binder-lifecycle-47848369335.json), full CI47848369124SUCCESS. Первые2прогона FAIL из-за неверного expected errno (EFAULT вместо driver EINVAL), не считаются PASS. **Transactions/HAL/GSI/phone RAM не проверены**, ready Android14 vendor kit ещё не найден, ветка source не installable image. **25–30%**, платных ресурсов нет.

## Новые способы проверки и реальный ARM32 Binder smoke

Изучены **18 upstream файлов из 8 проектов**, составлена [матрица из 22 методов с примерами и ограничениями](FIRMWARE-TEST-METHODS.md). Не заявляется выполнение suites по чтению документации. **47837641076 SUCCESS**: собственный ARM32 Rust init в реальном ARM64 kernel guest смонтировал private binderfs, создал устройство, получил Binder protocol**8** реальным ioctl; wrong-size request→EINVAL22, invalid-fd→EBADF9. [Evidence](evidence/arm32-binder-47837641076.json). **Transactions/HAL/Android/GSI boot не проверены**. Найдена важная оговорка checkvintf: без --kernel kernel requirements skip. Новый Binder test не снимает newer-vendor/Android14 blocker. Готовность **25–30%**, платных ресурсов нет.

# DoxaizOS — честный статус проекта

> Обновлено: 2026-11-23. Этот файл — ответ на вопрос «насколько готова DoxaizOS?» без приукрашивания. Правило проекта: «готово» = проверено прогоном, а не написано.

## Последний готовый ARM kernel / Rust ARM32 init результат

**47629371302 SUCCESS kernel/init:** pinned готовый Lineage virtio ARM64 kernel **6.18.32** реально загрузился в QEMU TCG и выполнил собственный Rust ARM32 `/init` (ELF32 ARM40). Serial marker подтверждён; завершение PID1 вызывает ожидаемую panic, QEMU exit0, не timeout. [Evidence](evidence/arm-kernel-rust-init-47629371302.json), [recipe/ограничения](READY-BASE-BOOT-ROUTE.md). CONFIG_COMPAT=y подтверждён static+own-init runtime. **Android/GSI/vendor/Binder ещё не проверены**, Android14 GSI старее upstream VM24.0: совместимость не подразумевать. Платных ресурсов нет. **25–30%**.

## Предыдущий ARM32 software-emulation результат

**47628492925 SUCCESS instruction smoke:** на бесплатном ARM64 runner без KVM Rust-authored 32-byte ARM32 fixtures реально выполнены QEMU TCG (virt/Cortex-A15): requested exits **0/37**, observed **0/37**. [Evidence](evidence/arm32-tcg-47628492925.json), [найденные Android-TCG kit leads и границы](READY-BASE-BOOT-ROUTE.md). Это **не Android/Linux boot**; GSI/kernel/vendor не загружались, 128MiB fixture не RAM Android. Следующий blocker — compatible ready Android boot kit, **25–30%**.

## Предыдущий поиск ARM boot-хоста

**47628111329 SUCCESS наблюдения:** бесплатный standard `ubuntu-24.04-arm` реально запущен, Rust увидел aarch64/Linux/4CPU/16324084KiB RAM, но **/dev/kvm отсутствует (errno2)**. Android/ARM32/VM не запускались. [Evidence](evidence/arm-host-47628111329.json), [разобранные ready-kit проекты и ограничения](READY-BASE-BOOT-ROUTE.md). Это не готовый KVM стенд; TCG/совместимый ARM kernel-vendor kit не проверены. Платных ресурсов нет, **25–30%**.

## Предыдущая проверка boot-маршрута

**47626481136 SUCCESS диагностики:** Rust прочитал реальный app_process32 из GSI: ELF32 ARM machine40. Нынешний бесплатный CF job — x86_64_only machine62: прямой boot этой A64 GSI на нём не подтверждается и не запускался. Это не запрет ARM emulation вообще. [Маршруты/ограничения](READY-BASE-BOOT-ROUTE.md), [evidence](evidence/boot-target-47626481136.json). Следующее исследование — готовый совместимый ARM boot kit; **25–30%**, без boot/performance claims.

## Предыдущая проверка допуска к выпуску

**47621575975 SUCCESS ожидаемого отказа:** Rust привязал refusal к SHA реального signed LAB image (2071322624 bytes), перечислил 8 незакрытых release blockers. **release_approved=false**, installable export отсутствует. Это lab-only assessment без positive approval API, не проверка телефона/универсальный release verifier. [Evidence](evidence/release-refusal-47621575975.json), [границы](READY-BASE-SECURITY.md). Signed auth/tree/negative tests снова PASS; images/keys удалены. **25–30%**, boot/performance не проверены.

## Предыдущий полный signed lab container результат

**47170817054 SUCCESS:** полный ephemeral-signed system container **2071322624 bytes**, signed vbmeta **1408 bytes**, footer/RSA/tree принят upstream с expected lab key; Rust digest/RSA/tree/root PASS. Signature mutation отвергнута exit1, signed SHA и verify восстановлены; затем прежняя unsigned lab-копия восстановлена с точным whole-file SHA equality. [Evidence](evidence/signed-container-47170817054.json). Это временный lab container, не signed release: keys/copies удалены, device trust/boot/partition fit/performance не проверены, **25–30%**.

## Предыдущий signed lab metadata результат

**47156991103 SUCCESS:** отдельный **1408-byte SHA256_RSA2048 lab vbmeta** подписан случайным одноразовым ключом. Rust digest/RSA PASS; upstream correct expected key PASS, wrong key FAIL, signature mutation FAIL, восстановление metadata SHA и correct-key verify PASS. [Evidence](evidence/signed-lab-47156991103.json). Keys/fixture/copies удалены, release key не создан, device trust/boot не проверены. **System container остаётся unsigned**, standalone fixture не добавлялся в него. Не installable firmware; **25–30%**.

## Предыдущий negative-control результат

**47141381985 SUCCESS:** upstream avbtool отверг четыре отдельные мутации реального unsigned lab container — payload/tree/root/footer (каждая exit 1 с ожидаемой причиной). Байты восстановлены, полный container SHA совпал, повторный verify exit 0. [Evidence](evidence/upstream-negative-47141381985.json). Это corruption detection, не trusted authentication/boot. Copies удалены, unsigned release не выпускается; **25–30%**.

## Предыдущий upstream cross-check и исследование примеров

**47140099298 SUCCESS:** полный unsigned lab container **2071322624 bytes** (payload+tree+metadata+footer) принят закреплённым upstream avbtool: `info_image`/`verify_image` exit 0, SHA256 system tree PASS. Algorithm=NONE, **никакой доверенной подписи/boot approval**. [Evidence](evidence/upstream-avbtool-47140099298.json), [изученные upstream-примеры и неприменимые TODO stubs](AVB-UPSTREAM-EXAMPLES.md). Copies удалены, installable release отсутствует; **25–30%**.

## Предыдущий unsigned laboratory metadata check

**47136642340 SUCCESS:** Rust сформировал **512-byte unsigned AVB0 fixture**, algorithm=NONE/auth=0/no key, flags=0; descriptor `system` указывает на новое дерево. Независимый Python parser подтвердил geometry/salt/root и tree consistency. [Evidence](evidence/unsigned-vbmeta-47136642340.json). Это только диагностические metadata bytes, **не vbmeta.img/подписанный AVB bundle**: footer/FEC/signature/device trust/boot отсутствуют, image copies удалены; **25–30%**.

## Предыдущий независимый laboratory tree check

**47134989444 SUCCESS:** отдельный Python/hashlib oracle независимо от Rust implementation проверил **2055127040 payload bytes / 16187392 tree bytes / 3 уровня** нового дерева изменённой копии: stored levels/root PASS. [Evidence](evidence/independent-tree-47134989444.json). Это consistency, не подписанный AVB bundle/device trust. Копии удалены, vbmeta/footer/FEC/signature/boot отсутствуют; **25–30%**.

## Предыдущий laboratory AVB preparation result

**47131073224 SUCCESS:** Rust создал новое SHA-256 дерево для уже patched compacted payload: **2055127040 payload bytes + 16187392 tree bytes = 2071314432 bytes**. Все 3 stored levels/root повторно проверены, payload prefix SHA неизменен при append. [Evidence](evidence/generated-tree-47131073224.json). Это **не AVB package**: vbmeta/footer/FEC/signature не созданы, boot/device trust/partition fit неизвестны. Копии удалены, no installable output; **25–30%**.

## Предыдущий AVB authentication/provenance result

**47128290425 SUCCESS:** digest header+aux и RSA2048 подпись исходного vbmeta корректны для встроенного ключа. **Публичный ключ совпал с общедоступным upstream AVB test key**, что не подтверждает исключительное происхождение ROM. Publisher identity/device trust/FEC/boot не проверены; altered image AVB не пересобран. [Evidence](evidence/vbmeta-authentication-47128290425.json), [границы](READY-BASE-SECURITY.md). Никакого ROM signing/bypass/flash; **25–30%**.

## Предыдущий AVB integrity result

**47125611534 SUCCESS:** Rust пересчитал исходный system SHA-256 hashtree: **1787154432 payload bytes → 3 уровня / 14077952 stored tree bytes**, все уровни и descriptor root совпали. [Evidence](evidence/verity-47125611534.json). Это content/tree consistency, **не** проверка подписи/доверенного ключа/FEC/device-chain и не допуск compacted/patch image к загрузке. Source SHA неизменен, copies удалены, **25–30%**.

## Предыдущий AVB diagnostic result

**47117439583 SUCCESS диагностики:** Rust прочитал 4 дескриптора оригинального vbmeta: `system` SHA-256 hashtree (data/hash blocks 4096, FEC roots=2) и 3 build properties. Точные tree/FEC offsets/sizes/salt/root digest сохранены в [evidence](evidence/avb-descriptors-47117439583.json). Payload/root/tree/FEC/RSA/trusted-key/device chain не проверены. AVB release-blocker остаётся; никаких подписей/bypass/flash, **25–30%**.

## Текущий AVB release-blocker

**46882174699 SUCCESS только диагностики:** у исходной GSI реально обнаружены AVB footer/vbmeta (algorithm_type=1, flags=0); у compacted/patched copies footer на EOF отсутствует. Подпись/ключ/digests/device-chain не проверены. Значит, ext4/fsck/patch PASS **не разрешают установку**; pipeline не сохранил исходный appended AVB package как валидную цепочку. [Evidence](evidence/avb-46882174699.json), [ограничения и следующий gate](READY-BASE-SECURITY.md). Никакого AVB bypass/подписи/flash не делалось; **25–30%**.

## Последний подтверждённый ext4 результат

**46867424515 SUCCESS: уменьшенная и исправленная disposable копия image, 2055127040 bytes (~1.914 GiB).** Rust pipeline: grow/unshare → `resize2fs -M` → fsck → preservation checks → две inert remote-support замены в новой compacted copy → readback/fsck/full byte diff. Проверки: 5474 regular files, 6665 inode, 6667 xattrs, 765 directories/8194 entries, 426 symlinks. После правки **439 changed bytes только в двух ranges**, остальной compacted baseline неизменен.

Результат на **239230976 bytes больше исходного** shared_blocks image; это не «похудение ROM» и не экономия RAM. 4 GiB использованы только как временный запас для unshare. Source SHA неизменен; копии удалены, финального installable image нет. [Evidence](evidence/minimize-image-46867424515.json), [границы](READY-BASE-SECURITY.md). Boot/AVB/vendor/partition fit/runtime security/ускорение не проверены; **25–30%**.

## Актуальный маршрут и история проверок

Ниже ранние результаты описаны на момент их прогонов. Более поздний двухфайловый patch-experiment выше не равен исправлению/выпуску финальной прошивки.


По запросу пользователя приоритет изменён: **готовая LineageOS/TrebleDroid Vanilla → проверка исходного ROM → минимальная адаптация с существующим Doxaiz Launcher**. [Кандидаты и ограничения](BASE-SELECTION.md). Собственная Android 17-сборка и новые Rust-службы больше не блокируют начало оценки готовой базы. Это изменение плана, не появление проверенной прошивки: A64 Vanilla кандидат загружен и прошёл контейнерный аудит (46160060387) и read-only FS inspection (46162262586): Android 14/SDK34, заявлен patch 2026-11-01, ARM32 runtime. Не установлен/не загружен; RAM/скорость не измерены.

[Состав готовой базы и минимальная адаптация](READY-BASE-ADAPTATION.md): реальный run 46166414296 SUCCESS, имена модулей app/priv-app и init entries извлечены без mount/boot. TrebuchetQuickStep/LineageSetupWizard отличаются от прежнего AOSP-эксперимента; ничего не удалено и ускорение не заявлено.

**Security blocker готовой базы:** run 46169653206 извлёк remote-support конфигурации (TCP ADB + reverse SSH). Активность не проверена; неизменённый image не одобрен для финальной установки. [Наблюдения и условия допуска](READY-BASE-SECURITY.md). Это не доказательство заражения и не уже исправленный hardened image.

**Rust-first:** новый PSI parser и одноразовый CLI реализованы в doxaiz-metrics без новых dependencies/resident service; CI 46170363841 SUCCESS (cargo tests + release smoke). Это диагностический компонент, не ускорение ROM, не Android-target build и не исправление remote/debug blocker. [Методика и ограничения](PERFORMANCE.md).

Rust hardening preparation: run 46171662508 SUCCESS — release-инструмент создал проверенные замены двух remote-support файлов из реального образа. **В system.img они ещё не применены**, security blocker не снят; [evidence/ограничения](READY-BASE-SECURITY.md).

Попытка Rust image edit 46173065193 **отказала до записи**: у prebuilt ext4 shared_blocks. Изменённый образ не создан; guard не обходился. [Причина и следующий безопасный этап](READY-BASE-SECURITY.md).

Read-only unshare feasibility: run 46178504921 записал диагностику успешно, но e2fsck dry-run exit 4 — не удалось выделить блоки для полного unshare. SHA исходника неизменен; normalized/modified image не создан. [Точные наблюдения](READY-BASE-SECURITY.md), не путать SUCCESS workflow со снятием blocker.

**Новый положительный результат — только host layout:** run 46179580865 SUCCESS. Rust-инструмент на отдельной 4 GiB копии выполнил resize2fs → unshare → финальный read-only fsck exit 0; shared_blocks снят штатным unshare, исходный SHA неизменен. Содержимое двух reviewed файлов сохранено, но полная сверка всех файлов/metadata отсутствует. Копия удалена, hardening не применён, boot/partition fit не проверены. [Evidence](evidence/normalization-46179580865.json). Это снимает host-техническое препятствие для следующего эксперимента, **не security blocker ROM**. Готовность пока **25–30%**.

**Расширенная проверка содержимого:** run 46180893633 SUCCESS — Rust сравнил inode identities/sizes и побайтово **5474 обычных файла / 2033029986 bytes** исходника и нормализованной копии. Различий нет; copy/dumps удалены. Directory entries/symlinks/special files/все metadata/xattrs пока не покрыты, hardening не применён. [Evidence](evidence/regular-content-46180893633.json). Это не полный manifest и не boot; **25–30%**.

**Core inode metadata:** run 46813271766 SUCCESS — выбранные семантические поля **6665 inode** (включая root, каталоги, симлинки, special) совпали; content 5474 файлов также совпал. Это не directory/hardlink topology, symlink targets, все flags/xattrs. [Evidence](evidence/inode-metadata-46813271766.json), [границы](READY-BASE-SECURITY.md). Hardening/boot не выполнены; **25–30%**.

**Directory/symlink preservation:** run 46816579461 SUCCESS — карты имён/inode/type **765 каталогов / 8194 entries** и цели **426 fast symlink** совпали. Повторно совпали regular contents/core metadata; исходник неизменен. [Evidence](evidence/directory-topology-46816579461.json). Полные xattrs/остальные flags ещё не сверены; hardening/boot отсутствуют, **25–30%**.

## Три уровня готовности

| Уровень | Состояние | Пояснение |
|---|---|---|
| 1. Спроектировано и написано (репозиторий) | **инвентаризация, не процент** | docs, overlay, CI, Rust-инструментарий, манифест, скрипты |
| 2. Образ ОС собирается и запускается | **0% boot** | полноценной своей сборки/загрузки нет; две offline-замены в disposable prebuilt copy проверены, копия удалена |
| 3. Работает на телефоне у пользователя | **0%** | не прошивалось и не тестировалось на железе |

Проценты выше — субъективные оценки объёма работ, не измеренная готовность. Сводная оценка до релиза 1.0: **~25–30%**.

## Статус по областям

| Область | Статус | Что проверено | Что нужно для «✅» |
|---|---|---|---|
| Исследование (RESEARCH, RUST-OSES, GSI) | 🔬 | Собраны ссылки на исследования; часть сведений об устройствах взята из агрегаторов и требует проверки по официальной wiki | — (поддерживаться актуальность) |
| Архитектура и бюджеты (ARCHITECTURE, PERFORMANCE) | 📄 | цифры согласованы между README/доки/`doxaiz-metrics` (400 мс / 5 % / 16 мс / 60 МБ / 1,0 ГБ / 220 МБ) | замеры на Cuttlefish и железе (Этап 4) |
| Документация (весь `docs/`) | ✅ | `check-docs-links.py`: локальные ссылки, 0 битых; внешние URL и достоверность утверждений этим не проверяются | — |
| Overlay `doxaiz_base.mk` (per-device/Cuttlefish) | 📄 | синтаксис makefile; пакеты/свойства по документации AOSP | `lunch <target> && m` на ПК (Этапы 2–3) |
| Overlay `doxaiz_gsi.mk` + `AndroidProducts.mk` (GSI) | 📄 | `gsi_arm64` наследование сверено по исходникам LOS lineage-24.0 и `build/make/core/board_config.mk`; `PRODUCT_ENFORCE_ARTIFACT_PATH_REQUIREMENTS=relaxed` по образцу mgsi/* | GSI-сборка на ПК ≥ 32 ГБ ОЗУ (Этап 5, 5-GSI) |
| Локальный манифест (`manifest/doxaiz.xml`) | 📄 | XML разбирается; совместимость удалений с полной Android-сборкой ещё не проверена | — |
| Rust workspace `doxaiz-perf` | ✅ | unit-тесты (в CI), граничные значения zram/heap | — |
| Rust workspace `doxaiz-metrics` | ✅ | Парсеры meminfo/am-start/gfxinfo/meminfo-pkg; добавлены 5 regression-тестов PSS по форматам ActivityThread Android 15/16 (синтетические фикстуры, не логи телефона); бюджеты машинно-проверяемы | проверка на устройстве (Этапы 3–5) |
| doxaiz-xtask `verify` | ✅ | 32/32 маркера в CI | — |
| CI (GitHub Actions, 5 джобов) | ✅ | Rust test+verify, Scripts, Docs, Launcher APK (информативно), настоящий Android Emulator (push) | — |
| Скачивание релизного APK лаунчера + sha256 | ✅ | Реальный downloader прошёл в CI run 46143688143; 26 offline-сценариев; обход checksum запрещён в build.sh; сертификат подписи не проверяется | отдельно проверить идентичность signing key |
| Launcher на штатном Android Emulator | ✅ | API 29 / x86_64 / 2048 МБ: install, HOME, resumed Activity, PID и сбор диагностики; [доказательство](EMULATOR-RESULT.md) | не заменяет проверку системного образа |
| Явный выбор HOME после settled reboot, modified stock | ✅ узкий эксперимент | Run 46157465718 SUCCESS: после удаления XML и 20 с writeback ожидания выбор Doxaiz, затем stock launcher переживает reboot; роль повторно не назначается | Не начальный HOME своего образа, не immediate power-loss durability; повторяемость отдельно |
| Doxaiz Launcher как начальный HOME в образе | 📄, найден реальный blocker | На modified stock AOSP XML preferred-apps не выбрал Doxaiz после Provision: оба launcher priority=0, chooser. XML убран из продукта. Для CF добавлен source patch Launcher3 HOME priority=-1, применён к точным LOS-исходникам; Doxaiz APK не меняется | Собрать наш образ, проверить начальный HOME без ADB назначения, recents, fallback и сохранность пользовательского выбора |
| Cuttlefish: эталонная ОС | ✅ инфраструктура, не DoxaizOS | Бесплатный public CI: AOSP boot/SELinux/services/reboot/userdata, [run 46146936541](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46146936541), 4096 МБ; повтор [2048 МБ SUCCESS](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46147167478) | Собрать и отдельно запустить наш комплект; [ограничения стенда](FIRMWARE-LAB.md) |
| Собственный Cuttlefish-продукт и доставка | 📄 | Зарегистрирован doxaiz_cf_x86_64_phone, mixed Make/Soong overrides; GNU Make-фикстура. Export/verify bundle: независимая build identity, SHA-256, pinned manifest; синтетические ZIP | Настоящие lunch/m, собственные артефакты и положительный boot; CI-путь bundle добавлен, stock negative control + cleanup [46150286844 SUCCESS](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46150286844); своей заявки/образа нет |
| Reboot/persistence своей VM | 📄 код, не реальный own-image PASS | Общий check-os-lifecycle.py: UUID ядра + boot_count, случайный userdata marker, службы/SELinux/fingerprint continuity, raw PSI/swap/ZRAM до/после; 18 synthetic lifecycle cases + guards. Own runner повторяет независимые firmware gates после reboot | Новая версия прошла на эталоне: run 46155232856 SUCCESS (не DoxaizOS); далее требуется свой образ. 19 локальных unittest methods не являются загрузкой ОС |
| GSI на реальном телефоне + DSU | ❌ | — | совместимый Treble-телефон с доступным DSU (не гарантируется для каждой модели); [GSI.md](GSI.md) §4–5 |
| Per-device порт (3–4 ГБ low-end) | ❌ | — | Xperia XA2 / Redmi Note 9/10S / Redmi 12C — [DEVICES.md](DEVICES.md) §7 |
| Подписанный OTA-релиз | 📄 | 8 offline-сценариев `ota.sh`: full/incremental, ключ, ошибки инструмента и ZIP, защита исходных файлов и сохранность старого OTA; реальные подписи и payload не проверены ([OTA.md](OTA.md)) | ключи + прогон `ota_from_target_files` на реальном дереве (Этап 7) |
| Rust Binder-сервис (`doxaiz-sys`) | 🔬 | исследование rsbinder завершено (см. RESEARCH §2.2, ROADMAP этап 6) | выбор библиотеки + прототип + интеграция |
| Чистые Rust-ОС (Asterinas/moss/BlueOS и др.) | 🔬 | исследование [RUST-OSES.md](RUST-OSES.md) | — (не блокирует 1.0) |

**Условные обозначения:** ✅ проверено прогоном · 📄 написано, не проверено прогоном · 🔬 исследование · ❌ нет

## Изменения этого файла — через PR

Правки STATUS.md — только с изменением фактов («📄 → ✅» допустимо только при приложенном логе прогона/скриншоте/CI).

## Проверка текущей среды (2026-11-23)

`bash scripts/preflight.sh .` завершился кодом 1: около 3 ГБ ОЗУ и 20 ГБ свободного диска; `/dev/kvm` отсутствует. В этой среде полная сборка Android и KVM-запуск Cuttlefish не выполнены.

Основной `build.sh` проверен в 10 offline-сценариях с подменёнными repo/envsetup/сетью; это подтверждает оркестрацию, но не совместимость Android-продукта или работоспособность образа. Сводная оценка готовности к релизу остаётся **~25–30%**.

Проверка сборочного продукта усилена: до `m` проверяются вычисленные модуль Launcher и свойства DoxaizOS. Это fail-fast конфигурации, а не доказательство состава конечного образа. На предыдущем этапе набор скриптов — 67 offline-сценариев; результаты реальной загрузки ОС отсутствуют.

## Настоящий Android Emulator (отдельно от прошивки)

Добавлен CI-job Android Emulator API 29 / x86_64 / 2048 МБ RAM с KVM на GitHub runner. Он устанавливает релизный Launcher, проверяет HOME/resumed Activity и сохраняет скриншот/логи. История и ограничения — [EMULATION.md](EMULATION.md). Это тест приложения на штатном Android, не сборка или загрузка образа DoxaizOS и не проверка Redmi 9A. Подтверждены успешные push-прогоны af60d6b и 2562957. Доказательства, artifact digest и границы результата — [EMULATOR-RESULT.md](EMULATOR-RESULT.md). Повышение оценки за Launcher-тест отозвано: он не подтверждает прогресс прошивки. Общая оценка прошивки остаётся ~25–30%; сборка прошивки не выполнена.

## Проверка именно прошивки

Исследована [лаборатория Cuttlefish/acloud и варианты машин](FIRMWARE-LAB.md), отдельно для сборки и запуска. Добавлен `check-firmware.py`: проверяет идентичность ожидаемой сборки, системное расположение пакета, low-RAM, SELinux и core services, не устанавливая APK и не меняя HOME. 13 offline-сценариев, общий набор — 80. Реальный запуск DoxaizOS этим не подтверждён. В emulator-smoke добавлен отрицательный контроль: штатный AVD должен отвергаться как не-DoxaizOS; отрицательный контроль подтверждён в [CI run 46146279694](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46146279694). Это проверка отказа на чужой ОС, не положительный запуск нашей прошивки.
