# Решение по безопасности готовой базы: пока НЕ рекомендовать для финальной установки

## Что реально проверено

[Run 46169653206](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46169653206), commit 88328bc, **SUCCESS анализа**, не security acceptance. Кандидат повторно совпал с gzip SHA-256 `7000876dee2b0f6f0814431626c495b0f254b00456c88964dee2a68473b3b146`. Из raw ext4 через read-only debugfs извлечены пять текстовых конфигураций; шестой фиксированный путь недоступен.

Полные тексты и их SHA-256 сохранены в [evidence](evidence/ready-security-46169653206.json). Это содержимое реального готового образа, не только просмотр upstream GitHub. Ничего из него не исполнялось, исходящий туннель не создавался, ADB не включался.

## Найден конкретный remote-support механизм

### `/system/etc/init/phh-remotectl.rc`

При `persist.sys.phh.remote=true` конфигурация задаёт `persist.adb.tcp.port=5555`, перезапускает adbd и запускает `phh-remotectl`. При значении `false` — порт 0, restart adbd, stop сервиса.

Объявление сервиса запускает `/system/bin/phh-remotectl.sh` с SELinux label `u:r:phhsu_daemon:s0`. В прочитанном объявлении нет `disabled`. **Нельзя заключать, что при отсутствующем true-trigger сервис гарантированно выключен**: остаются default class/startup ordering, остальные init files, persist properties и runtime. Не утверждаем, что он был активен: образ не загружен.

### `/system/bin/phh-remotectl.sh`

В бесконечном цикле с sleep 10 вызывается:

```text
dbclient -N -p 2222 -y -R <случайный порт>:localhost:5555 android-remote.phh.me
```

Точный текст в evidence содержит выражение вычисления порта и комментарий `FIXME: Don't ignore server pubkey`. Это reverse forwarding локального ADB порта на внешний SSH endpoint; ключ сервера в прочитанной команде явно не закреплён, используется `-y`. Это не обычный idle-компонент, который нужно просто удалить ради RAM.

**Что не доказано:** активный туннель на телефоне, возможность анонимного входа через ADB, bypass ADB authentication, содержимое server-side setup, поведение SELinux, доступность endpoint и вредоносный умысел автора. Наличие remote-support инструмента само по себе не является доказательством заражения. Не подключаться к endpoint для «проверки».

Upstream соответствие для независимого понимания: [TrebleDroid device_phh_treble, commit 94a405915c38e8c09fc01505a56c76c927fb45bf](https://github.com/TrebleDroid/device_phh_treble/tree/94a405915c38e8c09fc01505a56c76c927fb45bf/remote). Это не криптографическое доказательство, что весь бинарный образ собран из этого commit.

## Остальные прочитанные конфигурации

| Файл | Наблюдение | Чего не утверждаем |
|---|---|---|
| init-debug.rc | property-controlled записи в mmc speed/cache sysfs, условные mount/umount debugfs | Не доказывает активный тюнинг накопителя или конкретные effective properties |
| atrace_userdebug.rc | В `post-fs` chmod 0666 для ряда trace interfaces; комментарий оставляет access control SELinux | Не доказывает обход SELinux или фактическую доступность путей |
| logcatd.rc | `service logcatd` имеет `disabled`; старт определяется property-сочетаниями | Не доказывает постоянную запись логов на диск; удалять весь logd нельзя |
| `/system/etc/prop.default` | По этому пути не найден | Не означает безопасные default ro.adb.secure/ro.debuggable; значения могут приходить из других файлов/разделов |

Также уже известны `userdebug/test-keys`. Security patch `2026-11-01` — строка из build.prop, не аудит этих механизмов или vendor телефона.

## Решение для DoxaizOS

**Этот конкретный неизменённый image остаётся только исследовательским кандидатом. Не выдавать его за финальную безопасную прошивку и не советовать немедленную установку.** Положительный audit workflow означает успешное извлечение сведений, а не отсутствие blockers.

До производной финальной поставки необходимо:

1. Исключить remote-support механизм из производного образа как функциональность, а не просто записать `persist.sys.phh.remote=false`. Проверить отсутствие импортов/альтернативных start paths. Не удалять весь `dbclient` или adbd вслепую: зависимости изучать отдельно.
2. Разобрать ADB/debug defaults и release-key/user build стратегию; запретить безусловное включение сетевого ADB. Не отключать SELinux ради совместимости.
3. Зафиксировать все изменения/лицензии/исходники, пересчитать delivery hashes и проверить файловую систему/AVB/подписи. Удаление файла из ZIP не является корректной модификацией ext4 image.
4. Подтвердить runtime: эффективные properties, init service states, listening sockets, USB/ADB authorization, Enforcing, reboot/persistence, связь/камера/шифрование и rollback. Наблюдение только одного property не является доказательством отсутствия сетевого доступа.
5. Лишь после этого интегрировать Doxaiz Launcher с сохранением fallback/recents и измерять RAM/скорость. Никакого автоматического «RAM cleaner».

Эти шаги — **незакрытые требования**, не уже внесённое исправление. Готовый ext4 образ не менялся, собственного hardened image пока нет. При выборе другого prebuilt весь аудит повторяется; слово Vanilla не освобождает от проверки.

## Инструменты и проверка

Inspector теперь сохраняет точные тексты только фиксированных путей, размер и SHA-256, а `runtime_activation` всегда явно `unknown`. Отсутствующие файлы помечаются unavailable; большие тексты не публикуются в notices целиком. Все debugfs вызовы остаются read-only, ограничены timeout/CPU/address space/output size. Данные никогда не интерпретируются shell.

Локально: 26 unittest methods, **25 PASS + 1 SKIP** без e2fsprogs. Настоящий extraction на hosted runner подтверждён отдельно. **Готовность DoxaizOS: 25–30%**. Обнаружение blocker предотвращает небезопасную рекомендацию, но не повышает готовность прошивки.

## Rust: подготовка проверенных замен, пока без изменения ext4

Добавлен host-only crate `core/crates/doxaiz-hardening`, binary `doxaiz-harden-remote`. Без external dependencies, `unsafe`, shell execution, сетевых запросов, root и фоновой службы. На вход получает **два файла, извлечённых из образа**; их содержимое должно побайтно совпасть с reviewed policy из run 46169653206. Несовпадение хотя бы одного файла, symlink/ancestor, oversized/missing input или уже существующий output дают отказ. Input files не изменяются.

```bash
cargo run --release --manifest-path core/Cargo.toml \
  -p doxaiz-hardening --bin doxaiz-harden-remote -- \
  reports/ready-base/inspection/system-etc-init-phh-remotectl.rc.txt \
  reports/ready-base/inspection/system-bin-phh-remotectl.sh.txt \
  reports/ready-base/remote-patch
```

В новом каталоге создаются:

- `phh-remotectl.rc` — только комментарии: без service declaration, imports и property-trigger действий;
- `phh-remotectl.sh` — только shebang, комментарий и `exit 1`, без dbclient/цикла/сетевых команд;
- `NOTICE.txt` — completion record с `image_modified=false`, `boot_tested=false`, `runtime_security_verified=false`. Пишется последним; IO failure оставляет непригодный partial output, повторная запись запрещена.

Это подготовка **двух замен**, а не универсальный security scanner, не полная нейтрализация всех start paths и не готовый hardened ROM. Не копировать файлы вслепую на телефон: ещё нужны image integration, SELinux labels/modes, filesystem/AVB/подписи и runtime проверка. Если где-то есть альтернативный service с тем же script, простой `exit 1` может приводить к рестартам: наличие таких путей надо проверить до применения. Инструмент не трогает adbd/dbclient глобально и не выставляет произвольные «ускоряющие» properties.

Ready-base workflow собирает этот инструмент в release и применяет **к извлечённым текстовым файлам**, сохраняя маленький patch report. Исходный gzip/raw image не изменяется и не распространяется; подготовка замены не снимает запрет рекомендации исходного image. Скопированные `.original` policy inputs сохраняют upstream provenance; новая MIT crate не перелицензирует Android/TrebleDroid firmware. Review лицензий перед redistribution остаётся обязательным.

Rust tests проверяют точные outputs/неизменность inputs, отказ на drift/missing/oversized, повторный output и symlinks. Это host-tool tests, не Android runtime. Файловые race attacks от другого локального пользователя не моделируются; только собственный disposable workspace, без root. Rust здесь используется для нового собственного слоя, а не как заявление об ускорении готового Android.

### Подтверждённый результат Rust-подготовки

Workspace `cargo test` прошёл в полном [CI 46171240670](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46171240670), commit 6dfdf69, SUCCESS. Первая integration-попытка 46171240687 FAILED: ошибка shell wiring разбила аргументы, программа корректно завершилась с usage exit 2. Исправление de0d786 добавило regression test фактического workflow command с mock cargo.

После исправления [run 46171662508](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46171662508) **SUCCESS**: готовый gzip снова загружен/сверен, конфигурации извлечены read-only, реальный release Rust binary принял их точные bytes и создал две inert replacement files + NOTICE. [Полный patch evidence](evidence/rust-remote-patch-46171662508.json) получен через API, SHA текстов проверены локально.

**Не путать:** исходный system.img всё ещё НЕ модифицирован; ext4 integration/SELinux/AVB/runtime не выполнены. Это первый реально проверенный Rust patch-preparation шаг, не безопасная готовая прошивка. Общая готовность 25–30%. Локально Python suites: 27 methods, 26 PASS + 1 SKIP; Rust compiler отсутствует в sandbox, его compile/tests выполнены hosted CI.

## Rust: узкий эксперимент изменения КОПИИ raw ext4

Добавлен `doxaiz-experiment-image` в тот же Rust crate. Нужен явный `--allow-unbooted-experiment`. Это **не прошивальщик** и не универсальный image editor. Поддерживается только точный raw image SHA-256/размер из первого аудита, обычный файл с ext4/4096-byte blocks; block devices/symlinks/другие версии не принимаются. Shared-blocks filesystem запрещён, так как иначе нельзя гарантировать исключительное владение данными файла. Source image никогда не открывается на запись.

Узкий путь:

1. Проверить hash, ext4 layout и исходный `e2fsck -f -n` (только exit 0).
2. Через read-only debugfs stat получить **единственный** data extent каждого малого regular file. Любые иные flags, размер, hardlinks, multi-block layout или неизвестный формат — отказ. Содержимое вычисленного блока должно совпасть с reviewed bytes.
3. Создать новую копию образа; записать inert replacement в прежний byte range, дополнив пробелами/переводом строки до **прежней длины**. Не менять inode, directory entries, uid/gid/mode, xattrs/SELinux labels, extents или другие metadata. Две области должны находиться в разных data blocks.
4. Проверить debugfs cat/readback и точное совпадение inode stat до/после. Повторить e2fsck в режиме `-n`.
5. Побайтно сравнить ВСЮ копию с исходником: допустимы различия только внутри двух reviewed file ranges, размер image тот же. Повторно сверить hash исходника и вычислить hash результата.
6. Только после проверок записать completion `result.txt` с `boot_tested=false`, `avb_verified=false`, `release_approved=false`. Любой partial output не использовать.

Почему не rm/write: пересоздание inode через debugfs могло бы потерять SELinux labels/permissions. Этот эксперимент намеренно сохраняет всю metadata побайтно, но не подходит для файлов другого размера/layout. Проверка checksum FS не является AVB verification; любые существующие AVB hashes/signatures могут быть нарушены изменением data. Инструмент **не** отключает verity, не подписывает image и не объявляет его flashable.

В workflow gzip распаковывается только после предыдущего continuity audit; перед созданием двух raw файлов проверяется свободное место. Исходный raw и изменённый `UNBOOTED-NOT-FOR-FLASH.img` удаляются с disposable runner, **не загружаются в artifacts/релизы**. Сохраняется только маленький статический отчёт. Runtime активность, другие remote entry points, загрузка/vendor, Launcher integration и performance по-прежнему отдельно не проверены. Локальные file-race attacks исключены из модели; запускать только в собственном disposable workspace без root.

### Реальный отказ: у кандидата shared_blocks, изменения НЕ применены

[Run 46173065193](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46173065193), commit b05d3cb: **FAILURE**, точная API-visible причина: `shared_blocks filesystem refused: cannot prove exclusive file data ownership`. [Отрицательное evidence](evidence/image-experiment-refusal-46173065193.json). Отказ произошёл после проверки pinned raw SHA, **до** создания output copy и любых data writes. Успешные предшествующие audit/patch-preparation steps не означают, что image edit прошёл.

Причина существенная: ext4 shared_blocks допускает общие физические блоки данных. Прямая запись по extent могла бы затронуть не только выбранный логический файл. Нельзя просто снять feature flag, пропустить guard или считать Links=1 доказательством отсутствия shared data. Текущий инструмент намеренно не поддерживает этот layout.

Следующий проверяемый путь — сначала **read-only** оценка возможности unshare на disposable копии, затем отдельная нормализация/валидация и только после неё повторное планирование extents. Согласно [e2fsck manual](https://www.man7.org/linux/man-pages/man8/e2fsck.8.html), `unshare_blocks` требует свободного места, а в сочетании с `-n` симулирует выделение блоков. Этот этап пока **не запускался**. Нормализация изменит metadata/расположение данных: прежние физические offsets переиспользовать нельзя; потребуется отдельный baseline normalized image и новый набор проверок. Автоматического увеличения раздела/отключения AVB здесь нет.

Предыдущий run 46172565295 также FAILURE; его точные логи были недоступны (EOF), поэтому причина не приписывается задним числом. Obsolete cef5d72 run 46172516608 был отменён по запросу агента после добавления shared-block guard; положительный результат ему не приписывается. Full CI 46172565297 SUCCESS, включая Rust tests. В sandbox компилятора Rust нет; это реальная host CI-компиляция, не Android-target build.

**Итог:** готового модифицированного system.img нет. Реально обнаружен layout blocker и подтверждён безопасный отказ, а не успешное hardening. Готовность по-прежнему 25–30%.

## Реальная read-only оценка unshare: в текущем размере не выполнена

Добавлен Rust CLI `doxaiz-unshare-probe`. Он принимает только тот же точный raw SHA/размер и shared_blocks layout, не имеет режима записи, запускает фиксированный `e2fsck -n -E unshare_blocks`, затем повторно проверяет SHA исходного файла. Exit 0 CLI означает **диагностика сохранена**, а не успешный unshare; фактический код процесса/результат содержится в отчёте. Изменяемого/нормализованного image этот инструмент не создаёт.

Первый run 46177995619 FAILED из-за слишком большого вывода e2fsck. После этого Rust capture переделан: два reader thread одновременно дренируют stdout/stderr, сохраняя только ограниченные head/tail и полные byte counts. Память для логов не растёт вместе с потоком; середина отбрасывается, timeout сохраняется. Это host-tool threads только на время диагностики, не фоновые службы телефона. Unit test проверяет сохранение начала/конца и ограничение размера.

[Run **46178504921**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46178504921), adbf535: **SUCCESS записи диагностики**, при этом `supervisor_exit=4`, `diagnostic_completed=true`, `image_modified=false`. Полный CI [46178504852](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46178504852) также SUCCESS, включая Rust tests. [Небольшое evidence](evidence/unshare-feasibility-46178504921.json) содержит точные поля и API-visible excerpts.

Наблюдения:

- `input_unchanged=true`: SHA raw image до/после совпал.
- e2fsck сообщил `Could not allocate block in ext2 filesystem` / `Couldn't clone file` при попытке симулировать разъединение общих блоков.
- В конце симуляции указано `436317/436317 blocks`, warning о неустранённых проблемах и exit 4. Это состояние проверки/unshare dry-run, **не отдельное доказательство, что исходная readonly GSI испорчена**, и не измерение исходного свободного места до симуляции.
- stdout: 2177060 bytes, stderr: 184554 bytes. В artifact сохранены лишь bounded excerpts; API notices дополнительно сокращены. **Полных логов там нет**, их середина намеренно отбрасывается.

**Практический вывод:** полный unshare на текущем filesystem layout/размере не прошёл из-за ошибок выделения блоков. Это нехватка доступных блоков в данном filesystem для этой операции, не доказательство нехватки RAM/диска CI-хоста или телефона. Прямой image-edit guard остаётся включённым. Нельзя просто стереть shared_blocks flag или принудительно писать в старые extents.

Следующий этап требует отдельного проверенного пути: изменение layout только disposable копии с сохранением metadata/содержимого и повторным fsck, либо перепаковка/другой редактируемый upstream вариант после нового аудита. Размер раздела телефона не увеличивать по аналогии с host-файлом; AVB/partition bounds остаются непроверенными. На этом этапе никакие resize/unshare записи, APK-интеграция или выпуск image **не выполнены**. Готовность DoxaizOS остаётся **25–30%**.

## Положительный эксперимент: unshare на увеличенной disposable копии

После отрицательной read-only оценки добавлен отдельный Rust CLI:

```text
doxaiz-normalize-experiment --allow-unbooted-experiment PINNED_RAW_IMAGE NEW_REPORT_DIRECTORY
```

Это **не** `doxaiz-experiment-image`: прежний data-only CLI и его shared_blocks guard сохранены. Новый инструмент сначала повторяет source/path/SHA проверки и read-only диагностику, создаёт **новый обычный файл**, сверяет SHA копии и увеличивает только этот host-файл до 4 GiB. Затем запускает ограниченные timeout команды resize2fs → e2fsck unshare → read-only fsck. Для unshare используется write/repair режим только на disposable копии; возможные изменения e2fsck означают, что нужна дальнейшая независимая сверка всех файлов. Исходник остаётся неизменяемым входом, mount/root/запуск программ из Android image не используются. Нельзя передавать увеличенный image в прошивальщик.

[Run **46179580865**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46179580865), source 28c8a5b, **SUCCESS**:

- resize, unshare и финальный read-only fsck: exit **0**;
- shared_blocks feature после настоящего unshare отсутствует (отдельная Rust проверка superblock, не ручное стирание флага);
- `source_unchanged=true`: исходный SHA до/после совпадает;
- два исходных remote-support файла сохранили exact reviewed bytes;
- финальная сводка fsck: 6674/15360 files, 501161/1048576 blocks. Это состояние **увеличенной копии**, не RAM и не размер раздела телефона;
- hash экспериментальной копии: `40309c9f0db31b8db0736690990cb59c46b50462e190b42f5936a12f36591e37`. Не pin для произвольных будущих normalized outputs: timestamps/allocator/tool versions могут менять байты;
- копия **удалена инструментом**, наружу сохранены только небольшие отчёты. Нет downloadable/flashable image.

[Evidence](evidence/normalization-46179580865.json) содержит API notices. Для двух файлов stat/xattrs записаны до/после. В первом успешном run 46179331846 эти полные строки также получены отдельно и локально сравнены: все четыре пары равны, включая SELinux context. Это **не** полный filesystem metadata/content audit. Первый run потерял часть API notices из-за лимита GitHub на один step; во втором сообщения сгруппированы (5 notices), verdict публикуется первым. Full CI [46179580867](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46179580867) SUCCESS.

**Снято:** техническая невозможность сделать unshare именно на данном host-кандидате при наличии дополнительного места. **Не снято:** security acceptance ROM, полнота сохранения содержимого/metadata, интеграция замен, AVB, совместимость vendor и размер реального раздела, загрузка/работоспособность/экономия RAM. Предыдущий отрицательный результат остаётся верен для оригинального размера.

Следующий gate — независимый полный manifest содержимого/metadata до/после normalization (включая symlinks, hardlinks и xattrs), затем новый baseline и повторное планирование двухфайловой правки. Не использовать исходные offsets как разрешение на запись. Только после этого — отдельный patch experiment; ни загрузка, ни ускорение данным тестом не подтверждены. Общая готовность остаётся **25–30%**.

## Проверка всего обычного файлового содержимого после normalization

Добавлен dependency-free Rust модуль `content.rs`. Он читает allocation bitmap/inode tables обоих ext4, сравнивает наборы выделенных обычных inode и размеры, затем формирует debugfs batch dumps по **числовым inode**. Ни один путь внутри Android image не используется как host pathname. Все dump destinations — операторский каталог + число inode, без извлечения Android directory tree на хост. Каждая выгрузка обязана быть обычным файлом точного inode-размера; отсутствие/обрезка — отказ. Потоки сравниваются побайтово с фиксированными буферами, без загрузки гигабайтов в RAM.

[Run **46180893633**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46180893633), source b83e0cd, **SUCCESS**:

- наборы non-reserved allocated regular inode и их размеры до/после совпали;
- **5474 обычных файла**, **2033029986 logical bytes** сравнены побайтово, все равны;
- зарезервированные inode 1–10 исключены явно: resize inode — metadata файловой системы, не пользовательский regular file;
- source SHA неизменен; resize/unshare/final fsck exit 0; shared_blocks после unshare отсутствует;
- temporary dumps и увеличенная копия удалены. Сохранены только отчёты, не содержимое прошивки.

[Evidence](evidence/regular-content-46180893633.json), [полный CI 46180900433](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46180900433) SUCCESS. Новый SHA увеличенной копии отличается от предыдущего прогона: эти transformations не заявлены bit-reproducible. Поэтому проверяются **логические байты файлов**, а не равенство полного image SHA между разными normalization runs.

Границы поддержки: только 4096-byte ext4, ограниченное число inode/размер inode и descriptor, неподдерживаемые meta_bg/inline-data/encryption layouts отвергаются. Память ограничена буферами и небольшим inode map; временный disk I/O может быть существенным. Дополнительно установлен предел до 10000 обычных файлов и 4 GiB суммарного logical content, CI требует 10 GiB свободного места перед copy+dumps. Хостовые debugfs имеют timeout и bounded head/tail log capture.

**Это не полный filesystem manifest.** Все directory entries, symlinks, special files, hardlink topology и полные значения всех xattrs/metadata пока не сверены. Не предполагается, что fsck заменяет такую сверку. Старые offsets не становятся разрешёнными для редактора. Remote-support замены всё ещё не применены; security blocker/boot/AVB/vendor/partition fit/RAM остаются открыты. Прогресс — переход от двух content checks к проверке всего обычного файлового содержимого; готовность пока **25–30%**.

Повторный реальный run **46181124046** на c3ff0d0 также SUCCESS: 5474/2033029986 bytes, equality=true. Full CI **46181124022** SUCCESS, включая новые synthetic allocation-bitmap tests (allocated vs unallocated, directory vs regular, reserved inode exclusion, unsupported meta_bg и truncated input refusal) и streaming comparison tests (изменение последнего байта/длины/пустой поток). Это тесты host-парсера, не Android boot. Repeat verdict добавлен в тот же evidence JSON.

## Core inode metadata: 6665 выделенных inode сохранены

Rust scanner расширен: помимо полного обычного файлового содержимого он сравнивает карты **число inode → выбранные семантические поля inode**. Включены root inode 2 и все выделенные inode ≥11; resize/прочие зарезервированные inode исключены. Проверка охватывает обычные файлы, каталоги, симлинки и специальные inode, но **не их полную семантику**.

[Run **46813271766**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46813271766), source 95a3f6f, SUCCESS:

- **6665** inode: выбранные core metadata совпали до/после;
- повторно совпали все **5474 обычных файла / 2033029986 bytes**;
- source SHA неизменен, resize/unshare/final fsck exit 0;
- [full CI 46813271795](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46813271795) SUCCESS с Rust unit tests.

Выбранные поля: mode/type, UID/GID (low/high), link count, atime/ctime/mtime/dtime, generation; при declared extra inode fields — precision timestamps, birth time, high version, project ID. Размер проверяется для non-directory inode. Сравнение намеренно исключает **directory byte size, physical extent/block/xattr-block locations, block counts/checksum**: при resize/unshare/reindex физическое размещение меняется. Также пока **не сравниваются все inode flags, directory name→inode mappings, targets симлинков, special-device IDs и полные xattr значения**. Совпадение link count само по себе не доказывает сохранность hardlink topology.

Unit tests проверяют обнаружение изменений mode/UID/GID/link count/times/generation/project ID и исключение выбранных физических полей. Код проверяет declared extra inode size, чтобы не считать padding реальными полями. Новая проверка — дополнительный gate, не замена content audit и не разрешение hardening/flash.

[Точное evidence](evidence/inode-metadata-46813271766.json). В отчёте данного прогона старое поле `reserved_inodes_excluded=1-10` относится к **regular content audit**; metadata проверка дополнительно включает root inode 2. В последующем коде эти два scope подписаны раздельно. Копия удалена, защитные замены не применены; готовность **25–30%**.

## Directory topology и fast symlink targets: реальный PASS

Rust audit дополнен сравнением directory entry maps: для каждого выделенного каталога host debugfs выгружает содержимое **по numeric inode**, после чего Rust разбирает ext4_dir_entry_2 поблочно и сравнивает `raw filename bytes → (inode, file_type)`. Порядок записей/padding/htree размещение не считаются именами. Проверяются record bounds, alignment, допустимый type/name, отсутствие duplicate names, наличие `.`/`..`. Поддержка требует ext4 filetype feature; неизвестные layout не угадываются. Directory dump обязан иметь точный размер inode, хотя сам размер каталога может измениться при reindex.

Кроме того, scanner сравнивает inline target bytes всех fast symlink. Non-fast symlinks пока приводят к отказу, а не пропускаются. Для special block/char inode добавлена сверка device encoding, но **в данном кандидате таких inode среди проверенных не оказалось**: 5474 regular + 765 directory + 426 symlink = 6665. Это не реальный тест positive-path device-node handling.

[Run **46816579461**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46816579461), source 1c44667, **SUCCESS**:

| Проверка исходник → нормализованная копия | Результат |
| --- | --- |
| Каталоги | **765**, карты имён/inode/type равны |
| Directory entries, включая `.`/`..` | **8194**, равны |
| Fast symlink targets | **426**, равны |
| Regular contents | **5474 / 2033029986 bytes**, равны |
| Core inode metadata | **6665**, равны |
| resize/unshare/final read-only fsck | exit **0 / 0 / 0** |
| Original SHA | неизменен |

Это также проверяет сохранность name→inode связей hardlink в пределах выделенных каталогов, в дополнение к link counts. Не является независимым доказательством достижимости каждого inode из root или полной исправности исходного дерева — сравнивается сохранность до/после, fsck остаётся отдельным gate.

[Evidence](evidence/directory-topology-46816579461.json). [Full CI 46816579569](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46816579569) SUCCESS с synthetic directory tests (смена inode, битые record lengths, slash in name, truncated block). В API отчёте прежний агрегат `directories_symlinks_special_files_verified=false` не отменяет новые точные поля: он означал отсутствие полной проверки всех связанных semantics. В последующем коде переименован в `full_inode_and_xattr_semantics_verified=false` во избежание неоднозначности; directory dump budget дополнительно ограничен 512 MiB.

**Следующий незакрытый gate:** полные значения xattrs (включая SELinux и capabilities), а также оставшиеся semantic flags inode. Без этого не утверждается сохранность всех metadata. Защитные замены пока не применены, копия/dumps удалены, boot/AVB/vendor/partition fit не проверены. Готовность **25–30%**.

## Первая успешная правка реальной disposable копии — НЕ boot/release

**Текущий результат заменяет прежнее «замены ещё не применены» только для одноразового host-эксперимента.** В финальный образ/пакет для установки ничего не выпущено. Security blocker исходного prebuilt не снимается одним offline patch.

### Сначала — все xattr значения и оставшиеся inode flags

Dependency-free Rust `xattrs.rs` разбирает inline и single-block external ext4 xattrs, сопоставляя полные бинарные `(namespace index, name bytes, value bytes)`, а не только список имён/размеров. Physical value offsets/hashes/checksums не считаются значением. Проверяются границы, termination, duplicate keys и overlaps. EA_INODE и неподдержанные storage layouts приводят к отказу. После разбора значения канонизируются для сравнения независимо от физического порядка. Проверка охватывает в том числе SELinux/capability атрибуты, если они присутствуют; это проверка сохранности, не правильности политики безопасности Android.

Все inode flags также сравниваются, кроме EXTENTS как признака физического mapping и INDEX **только у каталогов**: последний может меняться при reindex. Исключение physical flags не означает разрешение на неизвестные data layouts: отдельные feature/layout guards остаются.

Реальный run **46860297080** на e90cd46 SUCCESS: **6667 xattr namespace/name/value** совпали, semantic flags равны, все предыдущие content/directory/symlink/core metadata checks повторно прошли. Full CI **46860297094** SUCCESS. Synthetic tests покрывают inline-relative и external absolute offsets, binary values, canonical order, duplicate keys, EA_INODE, bounds и entry/value overlap refusal; это не fuzz/security certification.

### Затем — две inert замены на новой копии нормализованного baseline

[Run **46860979175**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46860979175), source c52ae69, **SUCCESS**. [Full CI 46860993273](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46860993273) также SUCCESS.

Pipeline: pinned original → новая 4 GiB normalization копия → unshare/fsck → все сохранностные проверки → hash нового baseline → **ещё одна новая copy** → freshly planned mappings → две fixed-length padded замены → debugfs readback → fsck → полный byte diff с baseline.

- `/system/etc/init/phh-remotectl.rc`: в замене нет service/property actions TCP ADB/remote service.
- `/system/bin/phh-remotectl.sh`: inert script с `exit 1`, без reverse SSH команды.
- **439 изменённых байт**, все строго внутри двух заново определённых файловых диапазонов.
- **Весь остальной 4 GiB image побайтово совпал** с нормализованным baseline: inode/xattr/directory bytes не менялись на patch-этапе.
- inode stat до/после совпал; filesystem-level `debugfs cat` вернул точные expected padded bytes; `e2fsck -f -n` после правки exit **0**.
- original raw SHA не изменён. Нормализованная и patched копии **удалены**; retained только маленькие отчёты.

[Точное evidence и SHA](evidence/image-patch-46860979175.json). SHA копий описывают этот конкретный run, не гарантируют bit-reproducibility будущего normalization. Внешний CLI `doxaiz-experiment-image` всё ещё принимает только оригинальный pinned SHA и отказывает shared_blocks; приватный helper доступен pipeline только после нормализации и проверок. Ни arbitrary caller-provided hash, ни обход исходного guard через CLI не добавлены.

**Границы результата:** это первая подтверждённая offline-интеграция двух защитных замен в копию реального firmware image. Это не загрузка Android, не доказательство отсутствия иных remote/debug путей, не проверка ADB/SELinux/AVB в runtime, не полный независимый ext4 audit. General report поля `all_files_metadata_verified=false` / `full_inode_and_xattr_semantics_verified=false` намеренно остаются false: reserved metadata inode, физическое размещение и directory sizes исключены; internal checksums/layout не превращаются в проверку всей семантики. Точные положительные checks перечислены отдельно.

**Следующий этап:** уменьшить disposable копию после unshare, измерить реальный минимальный размер и снова выполнить сохранностные и patch checks; 4 GiB нельзя считать fitting Redmi 9A. Затем нужны AVB/vendor/boot проверки. Launcher не переписывался и ещё не интегрирован в этот image. Готовность пока **25–30%**, без обещания ускорения.

## Уменьшение после unshare: проверенный host image 2055127040 bytes

[Run **46867424515**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46867424515), source 34377c7, **SUCCESS**. Pipeline дополнен `resize2fs -M` **на disposable regular host file**, после unshare и read-only fsck. Не используется `-f`, mount/device resize или изменение partition table. После minimize снова выполнены fsck, все сохранностные проверки, новый mapping двух файлов, patch/readback и полный image byte diff.

| Величина | Bytes | Значение |
| --- | ---: | --- |
| Оригинальная GSI с shared_blocks | 1815896064 | ~1.691 GiB |
| Временное увеличение для unshare | 4294967296 | 4 GiB, лабораторный запас |
| Результат `resize2fs -M` без shared_blocks | **2055127040** | **~1.914 GiB**, 501740 × 4096 |
| Разница с оригиналом | **+239230976** | **+228.148 MiB / +13.17%** |

**Уменьшение относится к искусственной 4 GiB копии, не к оригинальному ROM.** Не заявляется уменьшение RAM, ускорение Android или освобождение storage телефона: без shared blocks преобразованный image больше исходного. `resize2fs -M` нашёл такой размер, но математическая минимальность для всех возможных pack/layout не доказана.

Rust дополнительно проверяет ext4 magic, block size, block count (с high word при 64bit feature), точное совпадение filesystem length и host file length, отсутствие пустого/неуменьшенного/обрезанного/с trailing bytes результата. Unit tests покрывают geometry/truncation/trailer/high-block rejection. Исходный raw SHA до/после совпал.

Повторные проверки **после minimize**:

- regular-file bytes: 5474 / 2033029986, равны;
- core metadata: 6665 inode, xattrs: 6667 значений, проверяемые flags равны;
- directory maps: 765 / 8194 entries, symlink targets: 426, равны;
- две inert remote-support замены: **439 changed bytes**, вне двух freshly planned file ranges ни одного изменения относительно compacted baseline;
- stat/readback/fsck после patch PASS, `e2fsck -f -n` exit **0**;
- compacted и patched host file имеют один размер: данные padded внутри прежних inode, size не меняется;
- исходник нетронут, copies/dumps удалены; installable artifact не публиковался.

[Evidence с точными SHA/API notices](evidence/minimize-image-46867424515.json). [Full CI 46867424237](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46867424237) SUCCESS, включая Rust geometry tests.

Теперь **4 GiB больше не обязательный размер результата** данного лабораторного пути: есть проверенный compacted+patched вариант ~1.914 GiB. Но size partition пользователя не получен и partition fit не подтверждён; размер исходного файла GSI не равен размеру system partition. Нельзя автоматически выбирать shrink/расширение раздела по этой таблице.

**Следующие gates:** определить AVB/footer/signature policy кандидата и допустимый способ запуска/доставки, не выдавая отсутствие footer за отключение verified boot на устройстве; совместимость kernel/vendor и реальная загрузка остаются непроверенными. 2GB RAM и broad GSI compatibility не доказываются размером ext4. Готовность **25–30%**, runtime/performance claims отсутствуют.

## AVB: у оригинала есть footer, у compacted/patch copies на EOF нет — RELEASE BLOCKER

[Run **46882174699**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46882174699), source d6a07df, **SUCCESS диагностического pipeline**, **НЕ** AVB/security/boot PASS. [Full CI 46882174697](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/46882174697) SUCCESS с Rust footer/header tests.

Новый dependency-free Rust parser `avb.rs` читает ровно 64 bytes на EOF, при `AVBf` — bounded 256-byte `AVB0` header по проверенному offset. Проверяются big-endian offsets/размеры, overflow, границы authentication/auxiliary subregions, версии/reserved fields и alignment. Это **структурная инспекция выбранных полей**, без криптографической проверки, чтения ключа доверия или проверки descriptor digests. Наличие структурно корректных полей не означает допустимую подпись.

Форматы сверены с конкретным upstream [AvbFooter](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/libavb/avb_footer.h) и [AvbVBMetaImageHeader](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/libavb/avb_vbmeta_image.h). Никакой код внутри Android image не выполняется.

| Наблюдение | Оригинальный raw image | Compacted / patched copies |
| --- | --- | --- |
| File length | 1815896064 | 2055127040 |
| AVB footer **на конце файла** | **есть** | **нет** |
| Footer original image size | 1787154432 | — |
| vbmeta offset / size | 1815478272 / 1728 | — |
| algorithm type / flags | 1 / 0 | — |
| auth / aux block bytes | 320 / 1152 | — |
| rollback index / location | 1793491200 / 0 | — |
| descriptor bytes | 584 | — |
| Signature / trusted key / digests verified | **нет** | **нет** |

[Точное evidence](evidence/avb-46882174699.json) включает API notices всех трёх этапов. Исходный SHA не изменён; content/metadata/topology/xattrs, shrink и узкая patch-проверка снова PASS. Копии удалены.

**Практический вывод:** наш лабораторный ext4 pipeline не сохраняет исходный appended AVB package как валидную цепочку загрузки. Shrink даёт файл точно filesystem length, без исходного EOF footer; unshare и patch также меняют защищаемые данные. Поэтому нельзя считать compacted result пригодным для установки только потому, что fsck прошёл. Прежний full-image diff доказывает лишь узость двухфайлового patch относительно *уже нормализованного* baseline, а не сохранение AVB исходной GSI.

Нельзя просто вернуть старые footer/vbmeta поверх новых данных: исходные digest/signature не подтверждают изменённое содержимое. Также **отсутствие footer на новом EOF не доказывает** отсутствие старых AVB bytes где-то внутри файла, отсутствие external vbmeta/chain или отключение Verified Boot на телефоне. `flags=0` относится к считанному image header, не к device lock/bootloader policy.

**Следующий gate:** разобрать descriptor types/partition names/hash-tree параметры исходного vbmeta и проверить их данные независимым способом; установить допустимую device-chain/partition policy до любого release. Re-signing собственным ключом сам по себе не сделает ключ доверенным для bootloader. Здесь **не** выполнялись отключение verity/verification, подпись «для установки», unlock/flash, изменение vbmeta устройства или телефонных разделов. Runtime/boot/performance remain unverified. Готовность **25–30%**.

## Дескрипторы оригинального vbmeta: system SHA-256 hashtree + FEC

[Run **47117439583**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47117439583), source a7f8903, **SUCCESS read-only диагностики**. [Full CI 47117439497](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47117439497) SUCCESS. Rust parser добавлен в `avb_descriptors.rs`, схемы сверены с upstream libavb headers на commit `5b9967317241775cdf985c9236741ac4243de420`.

Реально считаны **4 дескриптора** из bounded auxiliary region оригинального vbmeta:

1. **hashtree** для partition `system`:
   - dm-verity version **1**, hash algorithm **sha256**;
   - защищаемые image bytes **1787154432**;
   - tree offset **1787154432**, tree bytes **14077952**;
   - data/hash block size **4096 / 4096**;
   - FEC roots **2**, offset **1801232384**, bytes **14245888**;
   - descriptor flags **0**;
   - salt/root digest полностью сохранены в [evidence](evidence/avb-descriptors-47117439583.json).
2. property `com.android.build.system.os_version` = `14`.
3. property `com.android.build.system.fingerprint` = ранее считанный userdebug/test-keys fingerprint.
4. property `com.android.build.system.security_patch` = `2026-11-01`.

Среди этих четырёх дескрипторов **нет chain-partition descriptor**. Это **не** доказывает отсутствие external vbmeta chain на устройстве: текущий файл — лишь одно звено, device policy неизвестна. Property в vbmeta не является независимым подтверждением реального security patch level.

**Теперь причина AVB blocker конкретизирована:** system payload покрыт SHA-256 dm-verity tree и FEC, а не просто footer. После unshare/minimize/правок исходные tree/FEC и подпись нельзя переиспользовать как валидные для новых данных. Для будущего lab bundle потребуются пересчёт дерева, корректная компоновка AVB и отдельная проверка подписи/ключа; доверие bootloader к собственному ключу этим не возникает. Никакой такой bundle/ключ/подпись или bypass пока не созданы.

Что проверяет новый parser: bounded число/размер записей, big-endian поля, overflow/alignment, переменные длины, padding, reserved fields поддержанных записей, границы hashtree/FEC относительно host image, безопасное escaped отображение property bytes. Неизвестные tag сохраняются как **unparsed**, не интерпретируются и не становятся разрешением на выпуск. Типы hash/chain имеют только synthetic coverage; реально в этом файле встретились hashtree/property.

**Не проверено:** вычисление root digest по payload, равенство сохранённого дерева пересчитанному, FEC parity, RSA signature, доверенный ключ, external chain/rollback/device partition policy. Поэтому `descriptor_payload_hashes_verified=false`, `signature_verified=false`, `boot_approved=false` остаются явными. Повторный content/metadata/minimize/patch pipeline прошёл, копии удалены. Следующий безопасный этап — независимая read-only проверка SHA-256 hashtree исходника до попыток пересборки AVB. Общая готовность **25–30%**.

## SHA-256 дерево исходной GSI реально пересчитано: все 3 уровня и root совпали

[Run **47125611534**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47125611534), source d1766ea, **SUCCESS**. [Full CI 47125611538](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47125611538) SUCCESS. [Evidence с API-visible verifier полями](evidence/verity-47125611534.json).

Новый Rust модуль `verity.rs` не использует самописный SHA-256: добавлена точная прямая зависимость **RustCrypto sha2 0.10.9** (с транзитивными crates, без unsafe в нашем crate). Прежнее описание hardening crate как dependency-free теперь историческое; криптографический примитив сознательно взят из библиотеки. Это host verifier, не новый resident Android service. Транзитивные версии пока не зафиксированы Cargo.lock; reproducible dependency-resolution gate остаётся отдельной задачей.

Алгоритм/порядок уровней сверены с `calc_hash_level_offsets`/`generate_hash_tree` upstream [avbtool.py](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/avbtool.py): salt перед 4096-byte block, SHA-256 32 bytes, нулевой padding hash levels, хранение upper levels перед leaf level. Размеры уровней выводятся заново и сверяются с descriptor tree_size. Поддерживается только проверенный профиль: dm-verity v1, `system`, SHA-256, блоки 4096, flags=0, один hashtree descriptor; неизвестный профиль — отказ.

Результат **именно исходного образа**, без записи:

| Проверка | Результат |
| --- | --- |
| Payload bytes, прочитанные для пересчёта | **1787154432** |
| Stored tree bytes, сравненные побайтово | **14077952** |
| Уровни дерева | **3**, все совпали |
| Пересчитанный root vs descriptor root | **совпал** |
| FEC parity | не проверена |
| Подпись vbmeta / доверие ключу / внешняя chain | не проверены |

Первый уровень читается streaming с фиксированным блоком, последующие уровни ограничены 32 MiB (не весь Android image в RAM). Неподходящие tree size, root/salt/geometry, диапазоны, повреждение payload/tree/root вызывают отказ. Synthetic tests покрывают SHA-256 known vector, salt prefix, отдельные payload/tree/root mutations, layout нескольких уровней и wrong-size refusal. Это не performance benchmark и не formal/fuzz audit.

Это **согласованность payload ↔ сохранённое дерево ↔ root в текущем descriptor**, а не подлинность производителя: злоумышленник мог бы согласованно заменить все три. RSA/trusted key нужны отдельно. `descriptor_payload_hashes_verified=false` / `descriptor_digests_verified=false` в первом API notice были общими полями структурного parser scope, а ниже появились точные положительные verifier поля. В текущем коде общие labels уточнены (`descriptor_parser_does_not_verify_hashes` / `all_avb_authentication_verified`) во избежание противоречивого прочтения.

Сохранностные проверки compacted copy, две замены/readback/fsck/439-byte full diff повторно прошли. Исходный SHA неизменен, copies/dumps удалены. **AVB блокер изменённого образа не снят:** его tree/footer/signature не пересобраны, device trust/partition fit/boot неизвестны. Следующий gate — проверить vbmeta authentication отдельно от payload, не считать встроенный ключ доверенным. Готовность **25–30%**.

## RSA vbmeta проверена; ключ совпал с общедоступным upstream AVB test key

[Run **47128290425**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47128290425), source 64f7a37, **SUCCESS**. [Full CI 47128290370](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47128290370) SUCCESS. Новый Rust `authentication.rs` проверяет только профиль SHA256_RSA2048:

1. Читает bounded authentication/auxiliary regions vbmeta.
2. Пересчитывает SHA-256 от **header + auxiliary block**, сравнивает с auth digest.
3. Извлекает RSA modulus из встроенного AVB public key, формирует public SPKI DER с фиксированным AVB exponent 65537.
4. Вызывает host OpenSSL для PKCS#1 v1.5 SHA-256 RSA verification с timeout, не выполняя самописную RSA арифметику.
5. Удаляет временные public/message/signature файлы. Подпись ROM/изменение ключей не выполняется.

**Реальный результат:** digest совпал, RSA2048 подпись корректна **для встроенного ключа**. AVB raw public-key SHA-256: `22de3994532196f61c039e90260d78a93a4c57362c7e789be928036e80b77c8c`. Public SPKI SHA-256: `27f501a05553b8086eaea2ddabeb46c96b3ca30cd6ceb0d4f30e5bc0c543d507`.

### Важный provenance/security результат

Публичная часть ключа **совпадает** с опубликованным upstream [AVB testkey_rsa2048](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/test/data/testkey_rsa2048.pem). Для независимого сравнения public SPKI получен через OpenSSL из общедоступной test fixture в памяти; его SHA-256 точно равен считанному из image. Фикстура не сохранена в repo и **не использовалась для подписи**. В коде сохранён только публичный fingerprint для явного diagnostic label `matches_known_upstream_avb_test_public_key`.

Это **не доказательство заражения или подмены**. Но подпись общедоступным тестовым ключом не подтверждает исключительное происхождение от Andy Yan/издателя: тестовый signing material публичен. Поэтому даже RSA PASS вместе с payload/tree PASS не заменяет независимо проверенный publisher checksum/signature и device-chain trust. Строка `test-keys` в fingerprint сама по себе этого не доказывала; здесь отдельно сопоставлена математическая публичная часть ключа.

[Точное evidence](evidence/vbmeta-authentication-47128290425.json) содержит API notices, fingerprint и способ сравнения. В исходном notice `signature_verified=false` / `vbmeta_signature_verified=false` ещё относились к структурному/verity module scope; положительные поля нового authentication scope точны. В текущем коде общие labels переименованы, чтобы не смешивать подпись с publisher identity.

### Тесты и границы

[CI **47129423127**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47129423127) SUCCESS на f63768e: дополнительный synthetic test генерирует **новый случайный тестовый RSA key только на время теста**, строит маленький vbmeta, подписывает fixture и проверяет принятие. Независимо повреждает auth digest, RSA signature и signed header (в последнем случае plain digest пересчитывается, но RSA всё равно должна отказать). Эти ephemeral test keys не используются для ROM/release и удаляются. Также покрыты DER lengths, profile/region/truncation refusals. Реальная проверка AVB Montgomery acceleration fields `n0inv`/`rr` не реализована: математическая RSA verification использует modulus/exponent; runtime libavb acceptance из этого не следует.

Исходный payload/tree verifier, нормализация/minimize/content-metadata-xattr-topology checks и узкая 439-byte patch проверка повторно прошли. FEC, внешняя цепочка, rollback/device trust и boot остаются непроверенными; изменённый image не получил нового валидного AVB-пакета. Никаких test-key ROM signing, bypass, unlock, flash или выпуска installable image не было. Следующий gate — закрепить независимый источник происхождения и проверить допустимый лабораторный путь AVB пересборки без выдачи его за device trust. **Готовность 25–30%**, ускорение не измерено.

## Новое SHA-256 дерево для уже изменённого payload: построено и проверено

[Run **47131073224**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47131073224), source 43e135a, **SUCCESS**. [Full CI 47131088442](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47131088442) SUCCESS. После прежних minimize/preservation/two-file patch/readback/fsck/full-diff gates добавлен отдельный lab-only tree append на disposable patched copy.

| Поле | Реальный результат |
| --- | --- |
| Patched ext4 payload bytes | **2055127040** |
| Tree offset | **2055127040** |
| Новое tree bytes / levels | **16187392 / 3** |
| Host file после append | **2071314432 bytes** |
| Все записанные tree уровни совпали с повторным пересчётом | **да** |
| Root совпал с пересчётом | **да** |
| Payload prefix SHA до/после append совпал | **да** |

[Evidence с salt/root и API notices](evidence/generated-tree-47131073224.json). Salt детерминированно выведен из публичной LAB domain string; **это не секрет и не ключ подписи**. Root относится только к данному run: normalization не объявлена bit-reproducible.

Порядок важен: полный image diff с ровно **439 changed bytes в двух файловых ranges** проверяется **до** tree append. Затем записывается новое дерево за концом compact filesystem, и отдельная streaming SHA-256 сверка гарантирует неизменность всего исходного patched prefix. Нельзя читать прежнее «вне двух файлов изменений нет» как описание итогового файла с appended tree: дерево — дополнительная новая область.

Генератор читает payload streaming, держит bounded hash levels, пишет tree top-first. Verifier заново читает payload, проверяет выведенные размеры, все stored levels и root. **Генератор и verifier разделяют некоторые SHA256/level primitives**, поэтому это не полностью независимые реализации. Предыдущий real original-tree PASS проверял их против готового upstream tree; synthetic lab-root дополнительно пересчитан отдельным Python hashlib reference и закреплён в Rust test. Отдельного полного real-output avbtool cross-check пока нет. Synthetic test проверяет multi-level append, сохранность prefix и no-signature/footer labels.

**Что ещё НЕ создано:** vbmeta, AVB footer, FEC parity, подпись или delivery bundle. Image **не подписывался** ни upstream test key, ни собственным release key. Доверие bootloader, rollback/partition policy и загрузка не проверялись. Новый файл — лишь payload+tree, не AVB-валидный или installable пакет. Обе image copies удалены после diagnostics, сохранены только небольшие отчёты. Открытый AVB release-blocker сохраняется.

Следующий gate — независимый cross-check генерации/записанного tree и отдельное построение lab vbmeta структуры с явным отсутствием доверенной подписи, без ослабления release acceptance. Готовность **25–30%**, RAM/скорость/boot не измерены.

## Независимая проверка реального нового дерева: Python/hashlib PASS

[Run **47134989444**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47134989444), source 2818bc7, **SUCCESS**. [Full CI 47134989574](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47134989574) SUCCESS. [Точное evidence](evidence/independent-tree-47134989444.json).

Ранее генератор/проверка разделяли Rust primitives. Теперь до удаления patched+tree copy Rust запускает отдельный read-only **test oracle** `scripts/check-lab-verity.py`: Python/hashlib не импортирует Rust-код и не использует рассчитанные Rust hash-level buffers. Основной production/host pipeline остаётся Rust-first; Python — именно независимая проверочная реализация.

Reference самостоятельно выводит размеры/offsets уровней из geometry, читает payload blocks с диска, пересчитывает каждый stored tree block с salt-prefixed SHA256, включая нулевой padding, и проверяет верхний root. Upper-level input читается из уже проверенных stored lower levels. Память ограничена блоками, не всем image/tree. Проверяются geometry/report/file-size bounds, отсутствие конфликтующих обязательных report fields, exact reads. Это не вызов avbtool, но отдельная реализация layout/hash проверки; не независимый источник доверия ключам/metadata.

**Реальный результат:** **2055127040 payload bytes**, **16187392 tree bytes**, **3 уровня**; `stored_tree_matches_independent_reference=true`, `root_matches_independent_reference=true`, `shares_rust_tree_implementation=false`. Rust verifier также PASS, payload prefix после append неизменен. Root конкретного run сохранён в evidence, не обещается одинаковым между normalization runs.

Python reference использует geometry/salt/root из лабораторного отчёта: он проверяет согласованность данных, но не аутентичность отчёта или подпись. Нет vbmeta/footer/FEC/signature/device-chain/boot acceptance. Полный pipeline preservation/minimize/439-byte narrow patch проверен повторно; copies/dumps удалены, installable image не опубликован.

Тесты Python покрывают payload/tree/padding/root corruption, неверную geometry, truncation, двухуровневый layout; CLI regression отдельно проверяет multi-scope report и отказ при конфликте обязательных полей. При добавлении обнаружена неоднозначность общего `scope` в multi-section report: исправлена до итогового run, устаревший run 47134923944 явно отменён. В отчёте не объявляется его успех или причина неслучившегося завершения.

**Следующий gate:** lab vbmeta descriptor/container для нового дерева, с явным unsigned/untrusted статусом и отдельной независимой структурной проверкой; не использовать общедоступный signing key и не ослаблять boot/release gates. Готовность **25–30%**, реальная загрузка/RAM/скорость всё ещё не подтверждены.

## Лабораторный unsigned vbmeta: структура создана, независимая сверка PASS

[Run **47136642340**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47136642340), source 787b1bc, **SUCCESS**. [Full CI 47136642388](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47136642388) SUCCESS. [Evidence с полными 512 bytes в hex и fingerprint](evidence/unsigned-vbmeta-47136642340.json).

Новый Rust `lab_vbmeta.rs` формирует **512-byte in-memory fixture**, не полноценный image package:

- `AVB0`, required version 1.0;
- algorithm **NONE**, authentication block **0**, public key отсутствует;
- header flags **0** — никаких VERIFICATION_DISABLED/HASHTREE_DISABLED flags;
- auxiliary block **256 bytes**, один SHA-256 hashtree descriptor `system`;
- payload/tree geometry, salt/root взяты из только что созданного дерева patched compacted copy;
- FEC не заявляется (поля 0), release string явно `DoxaizOS UNSIGNED LAB NOT FOR FLASH`;
- никакого footer, подписи или изменения bootloader/partition table.

Rust parser повторно разбирает дескриптор и проверяет по нему дерево, затем отдельный Python/hashlib oracle **независимо разбирает все поля конкретного fixture profile** и сверяет geometry/salt/root с данными. Реально `unsigned_vbmeta_structure_matches_tree=true`, `unsigned_vbmeta_is_signature_verification=false`; 2055127040 payload bytes / 16187392 tree bytes / 3 уровня снова совпали.

Fixture **не добавлен в image и не сохранён как flashable vbmeta.img**: маленькие байты включены только в диагностический отчёт. Image copies удалены. Устаревший run 47136620855 явно отменён после изменения notice budget; успешный итог относится к 47136642340. Notice budget расширен лишь для ограниченного generated metadata (до 12000 chars), не для публикации содержимого ROM.

Rust tests покрывают algorithm/auth/key/disable flags и geometry/length refusal. Python tests независимо строят synthetic fixture и отвергают изменения algorithm, flags, descriptor tag/geometry, FEC, partition name, salt/root, padding. Это не сертификат совместимости libavb и не проверка подписи: **unsigned означает отсутствие аутентификации**, а не безопасный способ обойти проверку загрузки.

**Открыто:** полный lab AVB layout/footer и независимый upstream-tool cross-check, FEC (если выбран), подписанная аутентификация с корректной моделью ключей, device trust/rollback/vendor/partition fit, реальная загрузка. Общедоступный upstream test signing key не использовался. Не следует прошивать diagnostics fixture или доверять ему как release. Готовность **25–30%**, performance не измерен.


## Полный unsigned lab container и upstream avbtool PASS

Реальный run **47140099298** SUCCESS, full CI **47140099525** SUCCESS: Rust построил appended metadata+footer layout, закреплённый upstream avbtool `info_image`/`verify_image` завершился exit 0 и подтвердил footer, NONE vbmeta и SHA-256 system tree. Полный lab file **2071322624 bytes**, payload **2055127040**, tree **16187392**, overhead metadata/footer **8192**. Никакого ключа/подписи/FEC или disable flags не добавлено. Копия и host alias удалены; installable image не публикуется.

[Исследование множества конкретных upstream-примеров, включая небезопасные TODO stubs и ограничения verify_image](AVB-UPSTREAM-EXAMPLES.md). [Точный output/evidence](evidence/upstream-avbtool-47140099298.json). **NONE PASS не равен authenticated boot или доверию устройства**. Заглушки UEFI `trust any key`/`unlocked=true` не переносились. FEC parity upstream tool здесь тоже не проверяет. Следующий gate — реальные negative corruption checks через upstream tool; подписанная модель/device chain/vendor/partition fit/boot всё ещё открыты. Готовность **25–30%**.

## Четыре реальные отрицательные проверки upstream avbtool: все отказали

[Run **47141381985**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47141381985), source d5e7b83, **SUCCESS**. [Full CI 47141381976](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47141381976) SUCCESS. [Evidence с точными offsets и API diagnostics](evidence/upstream-negative-47141381985.json).

После успешного upstream `info_image`/`verify_image` на **2071322624-byte disposable unsigned container** Rust поочерёдно инвертировал **один байт**, запускал закреплённый avbtool, затем восстанавливал исходный байт:

| Мутация | Offset | Реальный exit / diagnostic |
| --- | ---: | --- |
| Payload | 4096 | **1**, hashtree does not match descriptor |
| Stored tree | 2055127040 | **1**, hashtree contains invalid data |
| Root digest в descriptor | 2071314906 | **1**, hashtree does not match descriptor |
| Footer magic | 2071322560 | **1**, Given image does not look like a vbmeta image |

Каждый исходный байт восстановлен с readback. После всех четырёх проверок SHA-256 **всего контейнера** совпал с baseline до мутаций, и повторный upstream `verify_image` прошёл **exit 0**. Payload/footer/root/tree негативные контроли не касались оригинальной GSI или телефона. Source SHA прежний; copies/alias удалены.

Критерий отрицательного PASS — именно exit **1** плюс ожидаемая diagnostic category, не любое nonzero. Timeout 124, signals, executable/missing Python, crash/exit 2/127/137 не считаются обнаружением повреждения; synthetic tests явно это проверяют. В следующем коде маркеры сужены от общей категории к точной фразе фактически полученной ошибки. Из-за лимитов GitHub конец большого API notice может обрезаться; четыре полных отказа и поля `restored_container_sha256_equal=true` / `restored_verify_image_exit=0` сохранены до подробного info output. Не заявляется наличие полного бесконечного/неограниченного лога.

**Чего это не доказывает:** unsigned контейнер остаётся без аутентификации. Проверки ловят несогласованные повреждения, но согласованная пересборка payload+tree+root злоумышленником тоже могла бы пройти. Это не замена подписи/доверенного ключа/rollback/device-chain и не проверка libavb в bootloader, FEC parity, Android boot или RAM/latency.

Устаревший повторный run 47141148153 явно отменён ради текущего теста; его успех/неуспех не используется как evidence. Все положительные preservation/minimize/patch/tree checks также пройдены. Следующий gate — отдельно определить модель подписанного lab bundle/доверия и delivery acceptance, не использовать upstream публичный signing key и не выпускать unsigned image как прошивку. Готовность **25–30%**.

## Одноразово подписанный lab vbmeta: правильный ключ PASS, чужой ключ и битая подпись FAIL

[Run **47156991103**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47156991103), source 7ce2c87, **SUCCESS**. [Full CI 47156990921](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47156990921) SUCCESS. [Evidence с полными результатами и только публичными fingerprints](evidence/signed-lab-47156991103.json).

Rust pipeline после всех предыдущих проверок генерирует **два новых случайных одноразовых RSA2048 key** для теста: correct и wrong. Закреплённый upstream avbtool создаёт **отдельный** signed metadata fixture из hashtree descriptor изменённого payload. Это **не** signing исходным публичным upstream test key и **не** release provisioning. Алгоритм — SHA256_RSA2048, flags=0, release string `DoxaizOS EPHEMERAL SIGNED LAB NOT FOR FLASH`.

| Проверка | Реальный результат |
| --- | --- |
| Standalone signed metadata | **1408 bytes**: header 256 + auth 320 + aux 832 |
| Rust header+aux digest / RSA signature | **PASS** для встроенного public key |
| Upstream verify с явно указанным correct expected key | **exit 0**, signature + system tree PASS |
| Upstream verify с другим independently generated key | **exit 1**, `Embedded public key does not match given key` |
| Инвертирован byte 288 в RSA signature | **exit 1**, `Signature check failed` |
| Восстановленная metadata SHA | **равна baseline** |
| Повторный verify с correct expected key | **exit 0** |

Таким образом проверена не только согласованность unsigned структуры, но и **аутентификация descriptor/root отдельным lab-ключом и отказ на чужом expected key**. До подписанного fixture также прошли original authentication/tree, normalization preservation, minimize, narrow 439-byte patch, независимый tree oracle, unsigned full container и четыре corruption controls.

**Границы:** standalone signed metadata описывает `system.img` в disposable sibling alias. Подписанный fixture **не добавлялся в system image**: appended system footer/vbmeta предыдущего этапа остаются unsigned. Это тест механизма, не готовый signed firmware bundle. Correct expected key создан в том же эксперименте, не взят из независимого device trust store. Это не означает, что bootloader Redmi 9A принимает ключ; rollback/vendor/partition fit/FEC/runtime ещё не проверены.

Private lab keys создаются в каталоге mode 0700, не печатаются и не входят в artifact paths. После завершения/ошибки helper удаляет оба ключа и signed fixture, а workflow `always` cleanup дополнительно удаляет их при прерывании pipeline. Это файловое удаление на disposable runner, **не** заявление о secure erase, hardware-backed signing или защищённом хранении release secrets. В evidence сохраняются только fingerprints и diagnostics, не ключевой материал. Release key не создавался, публичный upstream test key не применялся.

Следующий gate — явное разделение lab/release artifact policy и отрицательные delivery-gates для unsigned/untrusted/непроверенных образов до возможной упаковки, затем проверяемая стратегия реальной загрузки. Ни signatures PASS, ни expected-key PASS не заменяют device trust. Установочный образ не выпущен, copies/keys удалены, boot/RAM/скорость не измерены. **Готовность 25–30%**.

## Полный ephemeral-signed AVB container: не только standalone metadata

[Run **47170817054**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47170817054), source c783264, **SUCCESS**. [Full CI 47170816967](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47170816967) SUCCESS. Первый successful full-container run **47170105942** / full CI **47170105982** также SUCCESS; повтор сделан, чтобы front-load restoration verdict и сократить notice до доступного API бюджета. [Evidence с полной краткой сводкой](evidence/signed-container-47170817054.json).

Ранее был подписан лишь отдельный vbmeta fixture. Теперь Rust **временно** заменяет зарезервированные последние два 4096-byte блока disposable system container: unsigned metadata заменяются **SHA256_RSA2048 signed metadata**, footer обновляется на size **1408**. Payload/tree не перезаписываются, полный file size остаётся прежним. Private key случайный одноразовый lab-only, не upstream test key.

| Реальное поле | Значение |
| --- | --- |
| Full container bytes | **2071322624** |
| Payload bytes | **2055127040** |
| Tree bytes | **16187392** |
| Signed vbmeta offset / size | **2071314432 / 1408** |
| Flags / rollback index | **0 / 0**, лабораторные, не device policy |
| Upstream verify полного `system.img` с expected lab key | **exit 0**: footer + signed vbmeta + system tree |
| Rust inspection полного container | auth digest / RSA / stored tree / root **PASS** |
| Mutation signature byte **2071314720** | **exit 1**, Signature check failed |
| После восстановления подписи | signed whole-file SHA совпал, expected-key verify **exit 0** |
| Возврат прежних 8192 bytes unsigned tail | whole-file SHA исходной lab-копии **точно восстановлен** |

Это первый подтверждённый полный **подписанный lab container**, не только корректные unsigned bytes или отдельно подписанные metadata. `avbtool info_image` действительно увидел footer v1.0 и algorithm SHA256_RSA2048. Rust inspection независимо проверил mathematical authentication и пересчитал tree. Поля FEC=0, header flags=0; никаких verification-disable flags, unlock/flash или device callbacks-заглушек.

Для exact restoration helper сохраняет 8192-byte tail в RAM, выполняет проверки во внутреннем Result closure и затем восстанавливает tail **даже при ошибке проверки**; полная SHA сверка обязательна перед возвратом результата. При process kill восстановление не гарантируется, поэтому image всегда disposable, workflow cleanup — `always`, артефакты ограничены `.txt`. Report restoration=true появляется только после SHA equality. Эфемерные private keys, standalone metadata и обе image copies удаляются; retained только diagnostics/public fingerprints. Это unlink, не обещание secure erase.

**Уточнение предыдущих статусов:** фраза «system container остаётся unsigned» верна для прежних run и для восстановленной копии; в этом новом эксперименте существовало временное полное signed состояние, которое реально проверено и затем уничтожено. Persistent installable signed firmware всё ещё **не выпущена**. Keys/root/container hashes меняются между run и не являются release identity.

**Открытые gates:** ожидаемый ключ создан тем же тестом, а не доверенным device trust store; подпись не даёт bootloader доверия. FEC отсутствует, device-chain/rollback/vendor/partition fit/загрузка/runtime hardening/performance не проверены. Две offline remote-support замены не исключают другие debug paths. Launcher в эту GSI пока не интегрирован. Следующий этап — явная lab/release delivery policy, не допускающая выдачу ephemeral/untrusted/unbooted контейнера за финальную прошивку, и стратегия реального boot-теста. Готовность **25–30%**.

## Явный отказ выпуска, привязанный к live signed lab image

[Run **47621575975**](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47621575975), source df5dc96, **SUCCESS ожидаемого отказа**, не release acceptance. [Full CI 47621579556](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47621579556) SUCCESS. [Evidence](evidence/release-refusal-47621575975.json).

Новый Rust `release_gate.rs` вызывается, пока полный signed LAB container ещё существует. Он проверяет regular-file bound, footer/vbmeta offsets, алгоритм и точный lab label, самостоятельно потоково считает SHA-256 всего image. Hash должен совпасть с image, который только что прошёл upstream expected-key verification/Rust auth/tree. Report: `release_approved=false`, `expected_refusal=true`, `installable_artifact_exported=false`, восемь явных blockers:

1. ephemeral lab key не является подготовленным release/device trust root;
2. independent publisher provenance исходной базы не подтверждена;
3. device AVB chain/trust/rollback/FEC policy неизвестны;
4. partition fit не проверен;
5. kernel/vendor compatibility не проверена загрузкой;
6. modified-image boot/reboot/persistence отсутствует;
7. runtime remote/debug hardening не проверен;
8. существующий Doxaiz Launcher пока не интегрирован/не проверен в этой GSI.

Это **lab-only отказная оценка**, а не готовый общий release exporter или evidence verifier. В ней намеренно нет положительного пути, caller-provided booleans или способа разрешить выпуск через CLI. Нельзя трактовать отсутствие API export как доказательство защиты от ручной публикации оператором; инструмент лишь не создаёт и не одобряет installable bundle. Будущий release path требует отдельного independently verified evidence contract. Performance measurement явно false, ускорение не заявляется.

Full signed image SHA данного run: `40952e9ec5ac18a42b1343a97873b8bfc178d8f78dcc4897ba7f2baf263fc0fb`, bytes **2071322624**. Оба значения совпали между auth/container и release-refusal отчётами. Signature/expected-key negatives, restore SHA, original preservation также PASS; images/keys удалены.

API notice обрезал хвост перечисления reasons; count/hash/основные refusal verdicts сохранены. Полный список выше взят из committed Rust constants и тестов; не утверждается, что все строки сохранились в API. В workflow refusal перенесён перед длинным container output для последующих прогонов.

Первый run **47621442041** остановился **до image pipeline**, на получении закреплённого upstream avbtool, curl exit22; точный HTTP status не получен (log download EOF). Это не отказ Rust/refusal parser. Добавлены bounded retries и alternate pinned raw/API routes с обязательным прежним SHA на обоих путях. Повторный run успешно получил идентичный script. Network metadata не может отключить checksum.

Rust unit tests проверяют неизменный refusal, восемь уникальных blocker IDs и отказ принимать отсутствующий/unsigned файл за live signed LAB. Это не device tests. Следующий приоритет — реальный boot-capable test target и сбор device-independent boot evidence, не дальнейшее объявление fsck/signature PASS «готовой прошивкой». Готовность **25–30%**.
