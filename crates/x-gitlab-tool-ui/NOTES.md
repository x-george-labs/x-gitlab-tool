# x-gitlab-tool-ui 实现笔记

## 状态：框架 + 功能已实现（Task 1-16）

在本机（Windows x64 MSVC）、`gpui-kit 0.13`、`gpui-pre 0.3.16` 上已验证：`cargo test --workspace`
全部通过（核心 45+2、UI 27），`cargo run -p x-gitlab-tool-ui` 可打开 1200×800 窗口且无 panic。

## 实际 API（以此为准）

```rust
use gpui_kit::*; // App/Window/Context/Render/div/Entity/Task/px/point/size/...

gpui_kit::application()
    .with_assets(gpui_kit::assets::Assets)
    .run(|cx: &mut App| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| MyView))
            .detach_and_log_err(cx); // 返回 Task<Result<..>>，不能 .expect()
    });
```

- `point`/`size` 是泛型，坐标是 `Pixels`：必须 `px(1200.0)`。
- `WindowOptions { window_bounds, titlebar, window_min_size: Option<Size<Pixels>>, ..Default }`；`Bounds::new(origin, size)`。
- 子模块引用同层模块用 `crate::...`。
- **`use gpui_kit::*;` 会引入名为 `test` 的宏，遮蔽内建 `#[test]`**：含内联测试的文件必须改用
  `use gpui_kit::{Div, Entity, ...};` 显式导入（本项目 `ui/operation_panel.rs`、`ui/profiles.rs` 已如此处理），
  否则测试目标会报 “recursion limit reached while expanding `#[test]`”。
- 组件：`component::button::{Button, ButtonVariants}`（`.primary()/.danger()/.disabled()`）、
  `component::checkbox::Checkbox`（`.checked()/.indeterminate()/.on_click()`）、
  `component::input::{Input, InputState}`（`cx.new(|cx| InputState::new(window,cx).placeholder(..))` → `Input::new(&entity)`，读取用 `state.read(cx).value()`）、
  `component::Disableable`。
- 异步：`Context::spawn(async move |weak, cx: &mut AsyncApp| ...)`；`App::spawn(async move |cx| ...)`；
  `Entity::update<C: AppContext>` 可用于 `App` 或 `AsyncApp`。

## 架构

- `crates/x-gitlab-tool-cli`：核心库（`config`/`service`/`workflow`/`i18n`）+ CLI。
- `crates/x-gitlab-tool-ui`：GPUI 桌面端，按 `db`/`gitlab`/`local`/`selection`/`operations`/`console`/`progress`/`runtime`/`state`/`ui`/`app` 分层。
- `AppState` 实现 `Render`（组合根见 `app.rs`）；`UiInputs` 持有文本输入实体；后台任务经 tokio runtime + mpsc 回传 `UiEvent`/`ConsoleLine`，`AppState` 消费后 `cx.notify()`。
- Profile 存 `~/.x-gitlab-tool/x-gitlab-tool.db`（Unix 目录 0700 / 文件 0600）；`Profile` 的 `Debug` 脱敏 `auth_key`。

## 本次实现范围与已知限制

已实现：Profile 增删改查/切换、远端根 group 加载与子节点懒加载、三态勾选、Fork、拉取到本地、本地目录扫描、
更新/切换分支/自定义指令（二次确认）、流式控制台、身份注入（`git -c user.name/user.email`）、克隆协议 SSH/HTTPS。

简化项（后续迭代）：

- 远端分页“加载更多”暂以刷新第一页代替；搜索框未接入。
- 勾选未加载的 group 只解析已加载子树；完整递归取 project 需要执行前调用 `collect_group_projects`。
- 本地根目录用文本框输入，未接入原生目录选择器（`prompt_for_paths`）。
- 自定义指令不经过 shell；空命令拒绝。

## 发布

- 根 `dist-workspace.toml`：`packages = ["x-gitlab-tool", "x-gitlab-tool-ui"]`，同一 tag 产出 CLI 与 UI 两个压缩包。
- Linux 构建 gpui 需要 xkbcommon/wayland/xcb/fontconfig 等系统库，已在 `dist-workspace.toml` 的
  `[dist.dependencies.apt]` 中声明，若上游依赖变化需按需调整。
- 启用/更新依赖后需重跑 `python3 scripts/generate-third-party-licenses.py` 刷新第三方许可。
