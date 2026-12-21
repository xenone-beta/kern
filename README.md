<div align="center">

<img src="docs/logo.svg" width="112" alt="Kern">

# KERN

**Монитор ПК для Windows 11: показывает, что происходит с железом и почему лагает**

[![Build](https://github.com/xenone-beta/kern/actions/workflows/build.yml/badge.svg)](https://github.com/xenone-beta/kern/actions/workflows/build.yml)
![Version](https://img.shields.io/badge/version-0.3.0-c99a4e?style=flat-square)
![Windows 11](https://img.shields.io/badge/Windows-11-1b1917?style=flat-square)
![Tauri 2](https://img.shields.io/badge/Tauri-2-8fa387?style=flat-square&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-b0635a?style=flat-square&logo=rust&logoColor=white)

[Скачать](https://github.com/xenone-beta/kern/actions) · [Возможности](#возможности) · [Сборка](#сборка) · [Настройка](#настройка)

<img src="docs/overview.png" width="860" alt="Главный экран Kern">

</div>

---

## Возможности

| | |
|:--|:--|
| **Железо** | CPU, GPU, RAM, температуры на круговых шкалах, автоопределение комплектующих |
| **Диагностика** | Подсказывает причину тормозов: перегрев, забитая память, тяжёлая программа |
| **Процессы** | Список с иконками, мягкое закрытие, принудительное только отдельным шагом |
| **Игровой режим** | Закрытие выбранного фонового софта одной кнопкой |
| **HUD** | Поверх экрана: нагрузка, пинг, FPS и 1% low. Угол и прозрачность настраиваются |
| **Система** | Диски, скорость сети, пинг, уведомления о перегреве, трей |
| **Установщик** | Свой, в стиле Kern: быстрая и выборочная установка, язык, акцент, удаление и восстановление |
| **Интерфейс** | Свой titlebar, боковое меню, компактный режим, RU / EN |

<div align="center">
<img src="docs/compact.png" width="300" alt="Компактный режим">
<br><sub>Компактный режим. Скриншоты сделаны на демонстрационных данных</sub>
</div>

## Установка

1. Открой [Actions](https://github.com/xenone-beta/kern/actions) и выбери последнюю успешную сборку
2. Скачай `Kern-Windows` из раздела **Artifacts**
3. Распакуй и запусти установщик. Дальше Kern обновляется сам (раздел Kern)

> [!NOTE]
> У установщика нет подписи, поэтому SmartScreen может показать предупреждение.

## Сборка

На GitHub: push в `main` или **Actions → Build Kern → Run workflow**.

Локально (Rust, Node.js 22, Visual Studio C++ Build Tools):

```bash
npm install
npm run dev     # разработка
npm run build   # установщик .exe
```

## Настройка

| Что | Как |
|:--|:--|
| HUD | `Ctrl` + `Shift` + `K`, в играх нужен оконный режим без рамки |
| Выйти полностью | Правый клик по иконке в трее → Выход |
| Температура CPU | Без настроек берётся из термозон Windows (иногда это плата). Точная: драйвер `KCPUTemp`, см. ниже |
| FPS и 1% low | Свой счётчик в ядре. Раздел Kern → «Запустить с правами», один запрос UAC |
| Пинг | Время TCP-подключения к `1.1.1.1:443` |

## Ядро и драйвер

Kern состоит из трёх своих частей, чужих программ и библиотек нет:

| Часть | Что делает |
|:--|:--|
| `kern.exe` | Окно, трей, HUD. Работает без прав администратора |
| `kern-core.exe` | Считает FPS (ETW) и температуру. Только чтение. Связь через именованный канал: открыть его могут только SYSTEM и ваша учётная запись, сетевых портов нет. Версия с правами администратора лежит в `Program Files\Kern`, куда обычные программы писать не могут |
| `KCPUTemp.sys` | Необязательный драйвер: одна функция, температура CPU. Открыть может только администратор, и только на чтение, одним клиентом |

> [!WARNING]
> `KCPUTemp` экспериментальный и не проверялся на железе. Windows 11 загружает только подписанные драйверы.
> Сборка подписывается одноразовым тестовым сертификатом, поэтому нужен режим тестовой подписи
> (`bcdedit /set testsigning on`, снижает защиту системы, требует выключенного Secure Boot)
> и сертификат `KCPUTemp.cer` в доверенных. Если не готов, просто не ставь драйвер: Kern работает без него.

## Стек

`Tauri 2` · `Rust` · `C (драйвер)` · `HTML / CSS / JS` · `sysinfo`. Видеокарты читаются через библиотеки их драйверов (NVML, ADL)

---

<div align="center"><sub>made by <a href="https://github.com/xenone-beta">xenone-beta</a></sub></div>
