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
