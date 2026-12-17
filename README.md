# x-gitlab-tool

> 一站式 GitLab 多仓库批量管理工具，同时提供 **命令行（CLI）** 与 **桌面端（GPUI）**。

`x-gitlab-tool` 用于批量管理 GitLab 项目组下的 Git 仓库：按项目组批量克隆、批量拉取与切换分支、批量执行 Git 命令；桌面端还支持可视化勾选仓库、批量 Fork 到新仓库、批量设置 Webhook 以及批量修改本地仓库提交身份。配置文件按 `[分组名]` 区分工作与个人身份，通过 `-p/--profile` 或界面 Profile 一键切换。

## 功能特性

| 能力 | 命令行 | 桌面端（GPUI） |
| --- | --- | --- |
| 多身份 Profile 管理 | `-p/--profile` 切换分组 | 账号列表、新增/编辑/删除 Profile，本地保存 Token |
| 按项目组批量克隆 | `init -g <组ID>` | 远端仓库树勾选项目 → 拉取到本地 |
| 批量 Fork 新仓库 | — | 远端仓库 → fork 到新仓库 |
| 批量设置 Webhook | — | 远端仓库 → 设置 Webhook（事件、Secret、SSL 校验） |
| 本地批量更新 / 切换分支 | `pull` / `checkout` | 本地仓库 → 更新 / 切换分支 |
| 批量修改提交人 | 克隆时通过配置写入提交身份 | 本地仓库 → 修改提交人 |
| 批量执行 Git 命令 | `exec` | 本地仓库 → 自定义指令（带二次确认） |
| 流式执行日志 | 终端输出 | 实时日志、搜索、折行、复制、清空、运行中停止 |

支持平台：Windows x64、macOS（Intel / Apple Silicon）、Linux（x86_64 / aarch64）。

## 界面预览

| 远端仓库操作 | 本地仓库操作 |
| --- | --- |
| ![远端仓库操作](docs/assets/remote-clone.png) | ![本地仓库操作](docs/assets/local-update.png) |

## 目录

- [仓库结构](#仓库结构)
- [桌面端 UI 使用说明](#桌面端-ui-使用说明)
- [一、安装](#一安装)
- [二、配置](#二配置)
- [三、命令与参数](#三命令与参数)
- [四、推荐使用流程](#四推荐使用流程)
- [五、安全建议](#五安全建议)
- [六、常见问题](#六常见问题)
- [隐私与远端策略](#隐私与远端策略)
- [授权许可](#授权许可)

## 仓库结构

本仓库是一个 Cargo workspace，同时维护命令行与桌面端：

- `crates/x-gitlab-tool-cli`：命令行工具 `x-gitlab-tool`，即 CLI 版本。
- `crates/x-gitlab-tool-ui`：桌面端 `x-gitlab-tool-ui`（基于 GPUI）。

GitHub Release 会同时打包 CLI 版本与 UI 版本两个压缩包。

## 桌面端 UI 使用说明

桌面端复用同一套核心库，提供 Profile 管理、远端 GitLab 树、本地仓库树、操作区与流式控制台。

```bash
cargo run -p x-gitlab-tool-ui
```

### 1. Profile 管理

![Profile 管理](docs/assets/profile-new.png)

首次使用先在 Profile 管理页配置 GitLab 账号：

1. 点击右上角“新增 Profile”。
2. 填写名称、仓库地址（例如 `https://gitlab.example.com`）、AuthKey、提交人和邮箱。
   AuthKey 使用 Personal Access Token，建议至少具备 `api` 或 `read_api` 权限（Fork、Webhook 等写操作需要 `api`）。
3. 选择克隆协议：`SSH` 或 `HTTP`。
4. 保存后账号会出现在“账号列表”，当前账号带有“当前”标记，可点击右侧图标编辑或删除。
5. 点击左上角“返回”按钮回到主界面；也可以点击右上角头像返回。

编辑已有账号：

![编辑 Profile](docs/assets/profile-edit.png)

Token 仅保存在本地 SQLite 数据库 `~/.x-gitlab-tool/x-gitlab-tool.db`，不会上传到任何服务器。

### 2. 远端仓库操作

![远端仓库操作](docs/assets/remote-clone.png)

1. 在顶部切换到“远端仓库”，并按需选择 `SSH` 或 `HTTP` 克隆协议。
2. 左侧“项目列表”：
   - 顶部显示当前 GitLab group 地址、项目数量和刷新按钮。
   - 使用搜索框过滤项目，展开 group 后勾选需要操作的仓库；支持进入子组和“返回上层”。
   - 私有项目会显示“私有”标记，底部显示已选项目数。
3. 右侧“选择操作”支持：
   - **拉取到本地**：选择目标目录和默认分支；目标地址支持绝对路径，目录不存在时自动创建；分支留空或填 `*` 时使用项目默认分支；提交人和邮箱来自当前 Profile。
   - **Fork 到新仓库（界面显示 `fork到新仓库`）**：

     ![Fork 到新仓库](docs/assets/remote-fork.png)

     填写目标 group 路径（例如 `group/subgroup`）后批量 Fork。
   - **设置 Webhook**：

     ![设置 Webhook](docs/assets/remote-set-webhook.png)

     填写 Webhook 地址、Secret（可选，用于验证请求的签名密钥），选择触发事件（Push、Tag、Merge Request、Issues、Note、Pipeline、Job、Wiki、Release）和是否启用 SSL 校验。
4. 勾选项目并填写必填项后点击“开始执行”。执行中按钮会变为“停止”，按钮左侧显示运行标记，可随时中断；完成后结果会汇总到底部日志。
5. 左侧刷新按钮只刷新项目列表，不会刷新整个窗口。
6. 操作卡片右上角的提示图标会显示当前操作所需的 Token 权限。

### 3. 本地仓库操作

![本地仓库操作](docs/assets/local-update.png)

1. 在顶部切换到“本地仓库”。
2. 输入本地根目录，或点击“选择目录”选择目录；扫描完成后左侧显示仓库树。
3. 左侧会显示仓库、当前分支和勾选状态；切换到“修改提交人”时，还会显示每个仓库当前的提交人 username。
4. 右侧“选择操作”支持：
   - **更新**：批量 checkout/pull 指定分支，支持多个分支用逗号分隔，`*` 表示仓库默认分支。
   - **切换分支**：批量切换到指定分支。
   - **修改提交人**：

     ![修改提交人](docs/assets/local-change-author.png)

     批量修改选中仓库的 `git user.name`；邮箱可选，留空则只修改提交人。执行完成后左侧 username 会自动刷新。
   - **自定义指令**：输入 git 参数，执行前会弹出二次确认；命令不经过 shell。
5. 本地操作同样支持运行中停止，执行日志实时输出在底部控制台。

### 4. 执行日志

- 底部控制台显示 API/git 实时输出，带时间戳，最多保留 5000 行，不同操作之间以分隔线区分。
- 支持日志搜索（回车确认，上一条/下一条跳转）、折行切换、复制和清空日志。
- 日志内容过大时，复制会自动改为导出 `.txt` 文件。
- 操作运行中可点击“停止”中断；停止后按钮和任务标记会恢复，控制台提示“操作已停止”。

已知限制（后续迭代）：远端分页“加载更多”暂以刷新第一页代替；未展开或未加载的 group 子树不会递归执行；自定义指令不经过 shell。

## 一、安装

### 方式 1：下载发布包

从 GitHub Releases 下载对应平台的压缩包，解压后直接运行。

- **CLI 版本**：`x-gitlab-tool`（Windows 为 `.exe`），支持 Windows x64、macOS Intel/Apple Silicon、Linux x86_64/aarch64。
- **UI 版本**：桌面端绿色包（Windows x64、Linux x86_64/aarch64）与 macOS `.dmg`（Intel/Apple Silicon）。
- Release 资源附带 SHA256 校验文件，可先校验再运行。

### 方式 2：从源码构建

```bash
# 构建 CLI
cargo build --release -p x-gitlab-tool-cli

# 构建桌面端 UI
cargo build --release -p x-gitlab-tool-ui
```

构建产物：

- CLI（macOS / Linux）：`target/release/x-gitlab-tool`
- CLI（Windows）：`target\release\x-gitlab-tool.exe`
- UI：`target/release/x-gitlab-tool-ui`（Windows 为 `x-gitlab-tool-ui.exe`）

## 二、配置

### 1. 创建配置文件

复制仓库中的示例文件到用户主目录：

```bash
cp .x-gitlab-tool-env.example ~/.x-gitlab-tool-env
chmod 600 ~/.x-gitlab-tool-env
```

也可以通过 `-e/--env-file` 指定其他位置。

### 2. 分组配置文件示例

```ini
# 顶层共享配置：所有分组都可以使用
# GITLAB_COMMIT_USER_NAME=<author_name>
# GITLAB_COMMIT_USER_EMAIL=<author@example.com>

[work]
GITLAB_BASE_URL=https://gitlab.example.com
GITLAB_ACCESS_TOKEN=<your_work_gitlab_access_token>
GITLAB_COMMIT_USER_NAME=<work_author_name>
GITLAB_COMMIT_USER_EMAIL=<work_author@example.com>

[personal]
GITLAB_BASE_URL=https://gitlab.com
GITLAB_ACCESS_TOKEN=<your_personal_gitlab_access_token>
GITLAB_COMMIT_USER_NAME=<personal_author_name>
GITLAB_COMMIT_USER_EMAIL=<personal_author@example.com>
```

说明：

- `[work]`、`[personal]` 是分组名，可以自行增加或改名。
- 分组内没有的配置项会回退到顶层共享配置。
- 同名配置以分组内的值为准。
- 配置文件支持 `#` 整行注释和 `export KEY=VALUE` 写法。
- 项目组 ID 不写入配置文件：每次 `init` 的目标组可能不同，需通过 `-g` 实时指定。

### 3. 配置项说明

| 配置项 | 是否必填 | 说明 |
| --- | --- | --- |
| `GITLAB_BASE_URL` | 必填 | GitLab 实例地址，结尾不要带 `/` |
| `GITLAB_ACCESS_TOKEN` | 必填 | GitLab 个人访问令牌，建议只授予 `read_api` 权限 |
| `GITLAB_CLONE_PROTOCOL` | 可选 | 克隆协议：`ssh`（默认）或 `http`/`https`；HTTP(S) 私有仓库需本机 git 凭据助手 |
| `GITLAB_COMMIT_USER_NAME` | 可选 | 克隆成功后写入仓库本地配置的提交作者名，也可用同名环境变量设置 |
| `GITLAB_COMMIT_USER_EMAIL` | 可选 | 克隆成功后写入仓库本地配置的提交邮箱，也可用同名环境变量设置 |

`GITLAB_COMMIT_USER_NAME` 和 `GITLAB_COMMIT_USER_EMAIL` 只会写入新克隆仓库的
`.git/config`，不会修改全局 Git 配置。只配置其中一项时，仅设置该项。它们没有
对应的命令行参数，优先级为：环境变量 > 当前分组 > 顶层共享配置。

### 4. 选择分组

```bash
# 使用 work 分组，组 ID 按本次目标实时指定
x-gitlab-tool init -p work -g 123

# 使用 personal 分组
x-gitlab-tool init -p personal -g 456
```

也可以通过环境变量指定分组，适合脚本或 CI：

```bash
X_GITLAB_TOOL_PROFILE=work x-gitlab-tool init -g 123
```

如果配置文件中只有一个分组，可以省略 `-p`，程序会自动使用该分组。
存在多个分组且没有指定时，程序会在缺少配置项时提示可用分组。

### 5. 配置优先级

对于 `GITLAB_BASE_URL`、`GITLAB_ACCESS_TOKEN`、`GITLAB_CLONE_PROTOCOL`：

```text
命令行参数 > 进程环境变量 > 当前分组 > 顶层共享配置
```

对应的命令行参数和变量：

| 配置项 | 命令行参数 | 环境变量 |
| --- | --- | --- |
| `GITLAB_BASE_URL` | `-l/--gitlab_base` | `GITLAB_BASE_URL` |
| `GITLAB_ACCESS_TOKEN` | `-k/--gitlab_access_token` | `GITLAB_ACCESS_TOKEN` |
| `GITLAB_CLONE_PROTOCOL` | `--clone-protocol` | `GITLAB_CLONE_PROTOCOL` |
| 分组选择 | `-p/--profile` | `X_GITLAB_TOOL_PROFILE` |

项目组 ID 只能通过 `-g/--gitlab_repo_group` 传入，不读取环境变量或配置文件，
避免误用上一次 `init` 的组。推荐把地址和令牌放在配置文件中，命令行只保留
`-p` 和 `-g`，避免令牌进入 shell 历史和进程列表。

### 6. 配置 GitLab SSH 密钥（Windows / macOS）

`init` 默认通过 SSH 地址克隆仓库，使用默认协议时首次运行前需要把本机公钥添加到 GitLab。
SSH 密钥用于克隆代码，访问令牌用于调用 GitLab API。

如果通过 `--clone-protocol http` 或 `GITLAB_CLONE_PROTOCOL=http` 使用 HTTP(S) 克隆，
则不需要配置 SSH 密钥；私有仓库需要通过本机 git 凭据助手提供用户名/密码或访问令牌，
程序不会把 GitLab API 令牌拼进仓库 URL。

#### macOS

1. 生成密钥（邮箱替换为你的 GitLab 邮箱，一路回车使用默认路径）：
   ```bash
   ssh-keygen -t ed25519 -C "<你的邮箱>"
   ```
2. 复制公钥：
   ```bash
   pbcopy < ~/.ssh/id_ed25519.pub
   ```
3. 打开 GitLab，点击右上角头像 → **编辑个人资料 / Edit profile** → **SSH 密钥 / SSH Keys**
   → **添加新密钥 / Add new key**，粘贴公钥后保存。
4. 验证：
   ```bash
   ssh -T git@<你的GitLab域名>
   ```
   出现 `Welcome to GitLab, @username!` 表示配置成功。

#### Windows

1. 在 PowerShell 中生成密钥（Windows 10/11 通常已自带 OpenSSH）：
   ```powershell
   ssh-keygen -t ed25519 -C "<你的邮箱>"
   ```
   默认保存到 `C:\Users\<用户名>\.ssh\id_ed25519`。
2. 复制公钥：
   ```powershell
   Get-Content $env:USERPROFILE\.ssh\id_ed25519.pub | Set-Clipboard
   ```
3. 在 GitLab 中按上面的路径添加 SSH 密钥。
4. 验证：
   ```powershell
   ssh -T git@<你的GitLab域名>
   ```

> 只上传 `.pub` 公钥，不要泄露没有 `.pub` 后缀的私钥。
> 如果提示 `ssh-keygen` 不存在，在“设置 → 应用 → 可选功能”中安装“OpenSSH 客户端”。

### 7. 生成 GitLab 访问令牌

1. 打开 `https://<你的 GitLab 地址>/-/user_settings/personal_access_tokens`
2. 点击“添加新令牌”
3. 至少勾选 `read_api` 权限；使用 Fork、Webhook 等功能需勾选 `api`
4. 创建后立即复制令牌

> 令牌只在创建后显示一次，刷新页面后无法再次复制。

![添加新令牌](docs/assets/gitlab-api-token.png)

### 8. 获取项目组 ID

进入目标项目组页面，打开右上角菜单，复制 Group ID：

![复制项目组 ID](docs/assets/gitlab-group-id.png)

> 组 ID 只用于 `init`，每次克隆不同项目组时通过 `-g` 传入；
> `pull` 和 `checkout` 只操作本地目录，不需要组 ID。

## 三、命令与参数

查看总帮助：

```bash
x-gitlab-tool -h
```

查看子命令帮助：

```bash
x-gitlab-tool init -h
x-gitlab-tool pull -h
x-gitlab-tool checkout -h
```

### 全局参数

| 参数 | 说明 |
| --- | --- |
| `-L, --lang <zh\|en>` | 界面语言，默认根据系统环境自动检测 |
| `-h, --help` | 查看帮助 |
| `-V, --version` | 查看版本 |

### init：批量克隆仓库

`init` 默认使用 SSH 地址克隆，首次使用请先完成“二、6 配置 GitLab SSH 密钥”。
如需使用 HTTP(S) 克隆，传入 `--clone-protocol http`（或配置 `GITLAB_CLONE_PROTOCOL=http`）；
私有仓库需先通过 git 凭据助手配置认证信息。

```bash
x-gitlab-tool init -p work -g 123
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-p, --profile <名称>` | 自动 | 使用的配置分组 |
| `-l, --gitlab_base <地址>` | 配置文件 | GitLab 实例地址 |
| `-g, --gitlab_repo_group <组ID>` | 必填 | GitLab 项目组 ID，每次 `init` 手动指定 |
| `-k, --gitlab_access_token <令牌>` | 配置文件 | 个人访问令牌 |
| `--clone-protocol <协议>` | `ssh` | 克隆协议：`ssh` 或 `http`/`https`；HTTP(S) 私有仓库需 git 凭据助手 |
| `-e, --env-file <路径>` | `~/.x-gitlab-tool-env` | 配置文件路径 |
| `-d, --directory <目录>` | `.` | 仓库克隆到的父目录 |
| `-b, --branches <分支>` | `master` | 克隆后要切换的分支，多个用英文逗号分隔 |

示例：

```bash
# 使用 work 分组，克隆到 ~/work-projects
x-gitlab-tool init -p work -g 123 -d ~/work-projects

# 克隆后依次切换到 master 和 develop
x-gitlab-tool init -p work -g 123 -b master,develop

# 使用 HTTP(S) 克隆（私有仓库需先配置 git 凭据助手）
x-gitlab-tool init -p work -g 123 --clone-protocol http

# 使用其他配置文件
x-gitlab-tool init -p personal -g 456 -e /path/to/my-config
```

### pull：批量拉取分支

在指定目录的一级子目录中查找 Git 仓库，依次切换并拉取目标分支。

```bash
x-gitlab-tool pull -d ~/work-projects -b master
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-d, --directory <目录>` | `.` | 仓库所在的父目录 |
| `-b, --branches <分支>` | `master` | 要拉取的分支，多个用英文逗号分隔 |

### checkout：批量切换分支

```bash
x-gitlab-tool checkout -d ~/work-projects -b develop
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-d, --directory <目录>` | `.` | 仓库所在的父目录 |
| `-b, --branches <分支>` | `master` | 要切换的分支，多个用英文逗号分隔 |

### exec：批量执行原始 git 命令

在多个仓库中执行同一条 git 子命令。`--` 之后的参数会原样传给 git，不经过 shell；任一仓库失败时命令最终退出 1，但会继续执行其余仓库并打印汇总。

```bash
# 指定仓库
x-gitlab-tool exec -d ~/code -r api -r web -- status --short

# 对一级子目录中的所有 git 仓库执行
x-gitlab-tool exec -d ~/code --all -- branch -a
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-d, --directory <目录>` | `.` | 仓库所在的父目录 |
| `-r, --repo <相对路径>` | 无 | 要执行的仓库，相对 `-d`，可重复指定；不能使用绝对路径或 `..` |
| `--all` | 无 | 对 `-d` 下一级子目录中的所有 git 仓库执行，不能与 `-r` 同时使用 |
| `-- <git 参数>...` | 无 | 必填；原样传给 git 的参数，例如 `status --short` |

`-r` 会在执行前全部校验：只要有一个路径不存在或不是 git 仓库，就不会执行任何命令。`--all` 只扫描一级子目录，不会递归。

## 四、推荐使用流程

1. 使用默认 SSH 克隆时，按“二、6”配置 GitLab SSH 密钥；使用 HTTP(S) 克隆时，先配置 git 凭据助手。
2. 在 `~/.x-gitlab-tool-env` 中配置好 `work` 和 `personal` 两个分组；桌面端则在 Profile 管理页添加对应账号。
3. 克隆公司项目：

   ```bash
   x-gitlab-tool init -p work -g 123 -d ~/work-projects
   ```

4. 日常更新公司项目：

   ```bash
   x-gitlab-tool pull -d ~/work-projects -b master
   ```

5. 需要切换分支时：

   ```bash
   x-gitlab-tool checkout -d ~/work-projects -b develop
   ```

6. 处理个人项目时只需切换分组：

   ```bash
   x-gitlab-tool init -p personal -g 456 -d ~/personal-projects
   ```

## 五、安全建议

- 令牌只授予完成工作所需的权限，通常 `read_api` 足够；使用 Fork、Webhook 时再授予 `api`。
- 配置文件权限建议设置为 `600`，不要提交到 Git 仓库。
- 优先使用配置文件，不要在命令行使用 `-k`，避免令牌出现在 shell 历史和进程列表中。
- 定期在 GitLab 中撤销不再使用的令牌。
- 桌面端 Token 仅保存在本地数据库 `~/.x-gitlab-tool/x-gitlab-tool.db`，请勿将该文件提交或分享给他人。

## 六、常见问题

### 1. 提示“未找到配置 ... 可用分组 ...”

说明当前既没有通过命令行/环境变量提供配置，也没有在配置文件中找到对应项。
检查：

- `-p` 指定的分组名是否与配置文件中的 `[分组名]` 一致；
- 配置项名称是否拼写正确；
- `-e` 指向的配置文件路径是否正确。

### 2. 控制台报错 Host key verification failed

```text
⚠️  Host key verification failed.
⚠️  fatal: Could not read from remote repository.
⚠️
⚠️  Please make sure you have the correct access rights
⚠️  and the repository exists.
```

说明本机尚未信任 GitLab 的 SSH 主机密钥。先手动连接一次并确认指纹：

```bash
ssh -T git@example.com
```

将 `example.com` 替换成你的 GitLab 域名。确认后即可正常克隆。

### 3. 克隆成功但没有应用提交身份

提交身份只在 `git clone` 成功后写入。如果目标目录中已经存在同名仓库，`git clone`
会失败，此时不会覆盖该仓库已有的 `user.name` / `user.email` 配置。

### 4. Fork 或设置 Webhook 提示权限不足

这两项操作需要读写权限的访问令牌，请确认 Personal Access Token 已勾选 `api` 权限。
仅需克隆和读取项目列表时，`read_api` 即可。

### 5. macOS 提示“无法验证开发者”

macOS 首次运行从网络下载且未签名的 `x-gitlab-tool` 时，会提示“Apple 无法验证
‘x-gitlab-tool’是否包含恶意软件”。这是 Gatekeeper 的安全拦截，并不代表程序一定有问题。

1. 在首次提示框中点击“完成”（不要点“移到废纸篓”）。
2. 打开“系统设置” → “隐私与安全性”，向下滚动到“安全性”区域。
3. 找到被拦截的 `x-gitlab-tool`，点击“仍要打开”（旧版 macOS 显示为“允许”或
   “Open Anyway”），按提示输入登录密码或使用触控 ID。
4. 在再次弹出的确认框中选择“仍要打开”，之后即可正常运行。

  ![在隐私与安全性中允许运行](docs/assets/macos-blocked.png)

  ![确认打开](docs/assets/macos-open-anyway.png)

> 只应从本项目的 GitHub Releases 下载程序。如果页面中没有“仍要打开”，
> 请确认下载后至少启动过一次，再重新打开“隐私与安全性”页面查看。
>
> 如果提示“应用已损坏，无法打开”，且已确认文件来源可信，可以在终端执行
> `xattr -d com.apple.quarantine /path/to/x-gitlab-tool` 移除下载隔离属性。

## 隐私与远端策略

- `docs/assets/` 是 README 的依赖资源，已脱敏，**通过快照脚本公开到 GitHub**。
- 请勿把真实令牌、`.x-gitlab-tool-env`、数据库或日志提交到仓库；以上敏感文件已加入 `.gitignore`。

## 授权许可

本项目采用 **Business Source License 1.1（BSL 1.1）**，不是 OSI 认可的开源许可：

- **自用免费**：个人使用和企业内部生产使用、内部部署、内部修改无需商业授权。
- **商业授权**：销售、转售、打包售卖、贴牌、面向第三方的商业分发，或集成到
  面向第三方的产品和服务中心，需事先取得作者 x-george 的书面商业授权。
- **Change Date**：2030-12-13；到期后该版本按 `AGPL-3.0-or-later` 授权。

商业授权咨询：**work.george@outlook.com**

此前按 `AGPL-3.0-or-later` 发布的版本，其已取得的权利仍受原许可约束。

详见 [LICENSING.md](LICENSING.md)、[LICENSE](LICENSE)、
[LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md)、
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 及
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)。
