# Обновления Noctacord через GitHub Releases

С версии 0.1.62 установленный клиент Windows x64 проверяет обновления при запуске и каждые 6 часов. До этой версии для перехода нужен один ручной запуск нового установщика. Переносной EXE открывает страницу конкретной версии на GitHub.

Клиент загружает [latest.json](https://github.com/LOX593/Noctacord/releases/latest/download/latest.json) и [latest.json.sig](https://github.com/LOX593/Noctacord/releases/latest/download/latest.json.sig) без авторизации. Он проверяет подпись Ed25519 до разбора JSON. Для новой версии `X.Y.Z` допустим только установщик из `LOX593/Noctacord/releases/download/vX.Y.Z/Noctacord-Setup-X.Y.Z.exe`. Клиент проверяет размер и SHA-256 при скачивании и перед установкой. Установка откладывается на время звонка.

## Как выпустить новую версию

1. Поднимите версию в `Cargo.toml` и обновите `Cargo.lock`. Используйте обычную версию `X.Y.Z`, выше опубликованной. Не заменяйте файлы уже выпущенного тега.
2. В Windows с настроенным Rust и MSVC соберите и проверьте клиент. Остановитесь при любой ошибке.

   ```powershell
   $v = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
   cargo test --release --locked --bins
   ./scripts/build-installer.ps1
   node scripts/prepare-update.mjs prepare "dist/Noctacord-Setup-$v.exe"
   cargo test --release --locked --bin rustcord prepared_github_release -- --ignored --nocapture
   ```

   Сборка проверяет версии обоих EXE. Скрипт сверяет упакованный клиент с отдельным EXE и подписывает манифест существующим локальным ключом Windows. Открытый ключ в `assets/github-update-signing.pub` должен совпадать. Закрытый ключ хранится в `%LOCALAPPDATA%\Noctacord\Release\github-update-signing.dpapi` под защитой Windows DPAPI для текущего профиля. Он не загружается на GitHub. Ключ прежнего канала обновлений через сайт хранится отдельно. Если ключ недоступен, остановите выпуск до восстановления доступа к нему.

3. Зафиксируйте исходники, создайте тег `vX.Y.Z` на проверенном коммите и отправьте его в репозиторий. Создайте файл с описанием релиза в `dist/github-X.Y.Z/RELEASE.md`. Соберите черновик с пятью вложениями.

   ```powershell
   $dir = "dist/github-$v"
   gh release create "v$v" --repo LOX593/Noctacord --verify-tag --draft --title "Noctacord $v" --notes-file "$dir/RELEASE.md" `
     "dist/Noctacord-Setup-$v.exe" "dist/Noctacord-$v.exe" "$dir/SHA256SUMS.txt" "$dir/latest.json" "$dir/latest.json.sig"
   ```

4. Сверьте размеры и SHA-256 всех вложений с локальными файлами. Опубликуйте полный черновик как последний стабильный релиз. Не редактируйте JSON после подписания. Не назначайте последним релиз без манифеста и подписи.
5. Проверьте публичный релиз через код обновления клиента.

   ```powershell
   cargo test --release --locked --bin rustcord github_release_download -- --ignored --nocapture
   ```

   Сверьте выведенные версию и SHA-256 с новым установщиком. Тест проверяет сценарии актуальной и старой версии, скачивает установщик во временную папку и проверяет отсрочку установки во время звонка. Установщик не запускается.
