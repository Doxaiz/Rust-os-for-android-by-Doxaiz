# AVB: изученные upstream-примеры и что применено

Это исследование host-эксперимента, **не инструкция по прошивке Redmi 9A**.
Все ссылки закреплены на одном commit LineageOS mirror Android AVB:
`5b9967317241775cdf985c9236741ac4243de420`.
Файлы реально получены через GitHub API; отбор и выводы не основаны только на заголовках поиска.

## Документация, реализация и интеграции

| Источник | Что изучено | Решение для DoxaizOS |
| --- | --- | --- |
| [README: формат и цепочка](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/README.md) | Разделение integrity metadata, key trust, rollback и интеграции bootloader | Не считать дерево/подпись встроенным ключом доказательством device trust |
| [README: output_vbmeta_image / do_not_append_vbmeta_image](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/README.md#using-avbtool) | Метаданные могут жить отдельно или appended | Наши прежние 512-byte diagnostics не были полным image container |
| [README: calc_max_image_size](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/README.md#using-avbtool) | Нужен бюджет tree/FEC/vbmeta/footer, не только ext4 | Отдельно считать payload/tree/container bytes; partition fit неизвестен |
| [avbtool: calc_hash_level_offsets / generate_hash_tree](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/avbtool.py#L4049) | Salt-prefixed hashing, padding, top-first storage | Использовано в Rust layout; затем проверено отдельным hashlib oracle и upstream tool |
| [avbtool: hashtree verify](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/avbtool.py#L1530) | Descriptor partition name задаёт sibling filename; recompute root+stored tree | Для disposable copy создаётся только host-owned numeric pipeline alias `system.img`, затем удаляется |
| [avbtool: verify_image](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/avbtool.py#L2529) | Разделены подпись, optional expected key и descriptors | Tool PASS с NONE не выдавать за trusted signature |
| [UEFI avb_ops example](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/examples/uefi/uefi_avb_ops.c#L514) | **TODO stub** принимает любой public key, rollback=0, unlocked=true | **Не копировать** как production policy или способ достижения PASS |
| [avb_cert example overview](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/examples/cert/README.md) | Упомянуты rollback index management и vbmeta hash computation | Это отдельная интеграция; не утверждать, что cert/device policy уже реализованы у нас |

## Конкретные примеры upstream tests

Изучены сценарии в [test/avbtool_unittest.cc](https://github.com/LineageOS/android_external_avb/blob/5b9967317241775cdf985c9236741ac4243de420/test/avbtool_unittest.cc):

| Пример | Что полезно для нашей проверки |
| --- | --- |
| `AddHashtreeFooter` / `AddHashtreeFooterSparse` | Raw и sparse — разные случаи; наш pipeline принимает только pinned raw |
| `AddHashtreeFooterFEC` / `...FECSparse` | FEC — отдельная область и инструмент; наш новый lab profile её не создаёт |
| `AddHashtreeFooterCalcMaxImageSize` / `...WithFEC` | Нельзя приравнивать filesystem size к размеру partition bundle |
| `AddHashtreeFooterNoSizeOrName` | Footer layout, aligned vbmeta и verify_image; наш descriptor использует `system`, не пустое имя |
| `AddHashtreeFooterSingleBlock` | Special root case отличается от нескольких уровней; реальный payload многоблочный |
| `AddHashtreeFooterNoWrongPartitionSize` / `...RoundImageSize` | Bounds/alignment нельзя исправлять скрытыми допущениями |
| `AddHashtreeFooterWithPersistentDigest` / `...WithNoAB` | Пустой root digest и slot flags требуют отдельных профилей; наши guards их не поддерживают |
| `VerifyImageNoSignature` | **Успешная структурная проверка без подписи допустима для tool**, но не для нашего release acceptance |
| `VerifyImageOtherKeyMatching` / `...NotMatching` | Встроенный ключ не равен independently expected/trusted key |
| `VerifyImageCorruptedVBMeta` / `...BrokenSignature` | Digest/header/signature corruption должны приводить к отказу |
| `VerifyImageWithHashAndHashtreeCorruptHash` / `...CorruptHashtree` | Tree/root должны проверяться по payload; не только читать metadata |
| `VerifyImageWithHashAndZeroedHashtree` | Есть специальное разрешение zeroed tree; мы его **не передаём** |
| `VerifyImageChainPartition` / `...WithFollow` | Внешняя цепочка и expected keys — отдельный scope; неизвестны для телефона |

Наличие теста в upstream не означает, что весь upstream test suite запускался у нас.
Мы запустили именно закреплённый `avbtool info_image` и `verify_image` на нашем полном disposable lab container, без zeroed-tree или verification-disable options.

## Реальный cross-check, а не только чтение примеров

[Run 47140099298](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47140099298), source `230a09f`, SUCCESS:

- avbtool commit закреплён, исходный script **206964 bytes**, SHA-256 `2f8dfbf118e37566d8e3cf54fa252614955b7acc12c233a6b232068a3fae8f9f`;
- получение через GitHub API, SHA проверен в workflow **и** Rust перед запуском;
- Rust добавил metadata block + footer block к disposable payload+tree copy;
- **payload 2055127040 + tree 16187392 + lab metadata/footer overhead 8192 = 2071322624 bytes**;
- upstream увидел footer v1.0, vbmeta offset 2071314432, vbmeta size 512;
- `info_image` exit **0**, `verify_image` exit **0**;
- Algorithm **NONE**, auth=0, flags=0, FEC=0; явно **unsigned**, не authenticated/trusted;
- upstream пересчитал и принял `system` SHA-256 hashtree;
- новый layout не является signing/bootloader policy, installable image не выпускается;
- disposable image и alias удалены, оригинал и compact baseline не изменены этим append.

[Точные API notices/evidence](evidence/upstream-avbtool-47140099298.json).
[Сводные security gates](READY-BASE-SECURITY.md).

### Существенные ограничения найденных примеров

`verify_image` в данной версии не проверяет FEC parity: в hashtree verify есть соответствующий TODO. Поэтому даже его PASS по исходной GSI не заменил бы FEC audit. UEFI example содержит намеренно незавершённые key/unlock/rollback callbacks — их нельзя принимать за рекомендованную безопасную конфигурацию. В проект такие заглушки не добавлены.

Следующий gate: negative corruption checks именно через upstream tool на laboratory container, затем решение о модели подписанного lab/release bundle и допустимой цепочке загрузки. **25–30% готовности**, без boot/совместимости/performance proof.

## Применение corruption-примеров на нашем реальном контейнере

[Run 47141381985](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47141381985) SUCCESS: по мотивам upstream `VerifyImageWithHashAndHashtreeCorruptHashtree`/root/metadata негативных тестов Rust отдельно изменил payload/tree/root/footer и получил **четыре семантических отказа exit 1**. Затем байты восстановлены, полный SHA совпал и проверка снова exit 0. [Evidence](evidence/upstream-negative-47141381985.json). Это реальный hosted test, не лишь прочитанный пример; не проверка подписи или boot.

## Практическое применение expected-key/signature примеров

[Run 47156991103](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47156991103) SUCCESS: применены идеи `VerifyImageOtherKeyMatching`, `VerifyImageOtherKeyNotMatching`, `VerifyImageBrokenSignature`. Случайный одноразовый lab key подписал отдельный descriptor metadata fixture; correct expected key → exit 0, wrong key → exit 1, signature mutation → exit 1, восстановление SHA + correct key → exit 0. Rust authentication дополнительно подтвердил digest/RSA. [Evidence](evidence/signed-lab-47156991103.json). Это не device trust и не signed system image; ephemeral keys/fixture удалены, upstream test key не использовался.

## Полный signed container, а не только signed metadata

[Run 47170817054](https://github.com/Doxaiz/Rust-os-for-android-by-Doxaiz/actions/runs/47170817054) SUCCESS: временно установлен signed vbmeta+footer в целый disposable `system.img`, upstream expected-key verify прошёл footer/RSA/tree, Rust inspection — digest/RSA/tree/root. Отрицательный signature byte test дал exit1, восстановление signed SHA+verify PASS; затем прежний unsigned tail восстановлен с точным whole-file SHA equality. [Evidence](evidence/signed-container-47170817054.json). Никакого доверия device key или успешной загрузки из этого не следует; keys/copies удалены.
