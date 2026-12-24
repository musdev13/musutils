# Contributing

Thanks for contributing to `musutils`. The crate has one public API per module. Source modules live directly under `src/<module>/`, and each module is enabled by its matching Cargo feature.

## Development

- Keep optional dependencies behind the feature that needs them.
- `types` depends on `color`; other modules should remain independent unless there is a clear reason to add a dependency.
- Add or update integration tests in `tests/` and public API docs in `docs/pages/modules/`.
- Update the MkDocs navigation when adding a documentation page.
- Avoid adding compatibility aliases without a concrete downstream need.

While working, run only the checks for what you changed:

```sh
make quick T=vec
```

It runs the format check, Clippy, and the tests matching `T`. Do not rerun checks that passed if the code has not changed since; on failure, fix and rerun only what failed.

Run `make check` (all tests, formatting, and Clippy) once, at the end of the whole update or before a release.

## Вклад в проект

Спасибо за вклад в `musutils`. Для каждого модуля существует один публичный API. Исходники находятся в `src/<модуль>/`, а модуль включается одноимённой Cargo feature.

- Необязательные зависимости должны оставаться за соответствующими features.
- `types` зависит от `color`; остальные модули по возможности независимы.
- Добавляйте или обновляйте интеграционные тесты в `tests/` и документацию публичного API в `docs/pages/modules/`.
- При добавлении страницы документации обновляйте навигацию MkDocs.
- Не добавляйте совместимые псевдонимы без конкретной необходимости в downstream-коде.

Во время работы запускайте только проверки для изменённого: `make quick T=vec` (формат, Clippy и тесты, подходящие под `T`). Не повторяйте прошедшие проверки, если код с тех пор не менялся; при ошибке исправьте и перезапустите только упавшее. `make check` (все тесты, формат и Clippy) — один раз, в конце всей доработки или перед релизом.
