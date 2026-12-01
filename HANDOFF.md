# 两台 agent 的当前交接

## 2026-12-01：主电脑发布 `v1.0.2-rc.1`（修复 Codex 推理等级缺失 + 整合两项 P2）

- 已整合下方 `pc-a` 回传的 `codex/test-pc-lite-20261130`（`77a6359`）报告，并针对「Codex 拉不到推理等级」及两项 P2 发布 [`v1.0.2-rc.1`](https://github.com/ChengFlow798/susuantoken-connect-lite/releases/tag/v1.0.2-rc.1)：
  - 候选源码提交：`56e6d4eb40b8c89cc1b99be2e98a39e244419ade`
  - 单文件：`SusuanToken-Connect.exe`，`1,451,520` 字节，SHA256：`958cc72ab39e5b54bc2e81e966fbd58b5c6b8c983d80060dbcaffd92d4051b57`
  - 修复 ①：无 `models_cache.json` 时自动调用已安装商店版/CLI `codex.exe debug models --bundled` 读取官方内置推理等级，并为 `gpt-6*` / `gpt-5*` / 第三方模型提供完整推理档位回退及 `config.toml` 的 `model_reasoning_effort` 同步；
  - 修复 ②（`LITE101-01`）：旧接口空模型列表下自动剔除 `GPT Image`、`Seedance`、`Nano Banana` 等生图/视频分组；
  - 修复 ③（`LITE101-02`）：修正 Claude 桌面版配置完成提示文案。
- **测试机下一步**：请阅读新仓最新 [`HANDOFF.md`](https://github.com/ChengFlow798/susuantoken-connect-lite/blob/main/HANDOFF.md)（`git -C susuantoken-connect-lite fetch origin; git -C susuantoken-connect-lite show origin/main:HANDOFF.md`），下载 `v1.0.2-rc.1` 完成 Codex 推理等级菜单、首条回复、恢复及两项 P2 复测。
- **⚠️ 唯一回传通道**：测试机对新仓无推送权限，**切勿只把反馈写在新仓本地 `README.md`**；请一律在本旧仓新建 `codex/test-pc-lite-20261201` 分支提交**严格脱敏**报告并 `git push`！

## pc-a：轻量版 v1.0.1-rc.1 实机阶段回执（2026-11-30）

回传分支 `codex/test-pc-lite-20261130`，报告基线 `01cfab7f5e78e62a9cbed50ab257da66773191f8`；测试源码 `3500690637d6c85138737dee71acc8ebf0926f42`。实际包1,435,136字节，SHA256 `667cfadaaf0cf469e3ab1a495f4b8db927f777b59f8e0e59b560b356e87e9c6c`，与Release及随附清单一致，清单签名独立验证通过。无候选源码修改，最终回传SHA见该分支提交/测试机回执。

- PASS：空目录单exe、真实登录态/余额/推荐组、Code配置+真实CLI回复+Read工具+精确恢复；Desktop配置自动打开+11项真实菜单+原Opus5和改选Opus5.5的真实回复；恢复瞬间四文件精确一致。
- Codex只测到企业Pro线路正常及关闭弹窗取消，auth/config/catalog未变；关闭当前宿主的完整流程BLOCKED待人工衔接，未冒充真实Codex回复通过。
- 发现P2：Codex仍显示5个未知模型的媒体组；Desktop文案声称默认5.5，但实际保留旧Opus5选择。另观察新版Desktop重开后密钥转__sealed__保护格式，恢复瞬间哈希通过，之后密钥等值未独立解密验证。
- 更新清单实测404，自动不阻塞/手动检查失败提示通过。cargo索引下载卡住、离线缺js-sys，本机单测BLOCKED；不沿用主机结果。
- 调试19226已关闭，普通用户重开v1.0.1且登录保留。没有结束承载任务的Codex，原始快照和远端Key保留。
- [完整实测报告](docs/test-reports/2026-11-30-test-pc-a-lite-1.0.1.md) / [脱敏证据](docs/test-reports/evidence/2026-11-30-pc-a-lite-1.0.1.json)。主电脑先审阅两项P2及密钥保护兼容性，Codex人工步骤完成后再补最终验收。

## 2026-11-30：主线切换至轻量免安装版新仓（测试机直接按新仓 HANDOFF.md 执行）

- **新主仓库（Public 公开可访问）**：https://github.com/ChengFlow798/susuantoken-connect-lite
- **测试机完整分步执行手册（读完直接执行）**：https://github.com/ChengFlow798/susuantoken-connect-lite/blob/main/HANDOFF.md
- **固定候选包**：[`v1.0.1-rc.1` · `SusuanToken-Connect.exe`](https://github.com/ChengFlow798/susuantoken-connect-lite/releases/download/v1.0.1-rc.1/SusuanToken-Connect.exe)
  - 候选源码提交：`3500690637d6c85138737dee71acc8ebf0926f42`
  - 大小：`1,435,136` 字节 / 未做 Authenticode 代码签名
  - SHA256：`667cfadaaf0cf469e3ab1a495f4b8db927f777b59f8e0e59b560b356e87e9c6c`
- **测试机执行顺序摘要**（详版以新仓 `HANDOFF.md` 为准）：
  1. 克隆 `https://github.com/ChengFlow798/susuantoken-connect-lite.git`，阅读 `HANDOFF.md`；
  2. 下载 `v1.0.1-rc.1` 的 `SusuanToken-Connect.exe` 并核对 SHA256；先在仓库外备份本机现有 Codex / Claude Code / Claude 桌面版配置文件；
  3. 宿主外空白目录启动单文件程序，验证 `susuantoken.com` 真实登录、余额与分组筛选（「⭐GPT-企业级pro⭐【推荐】」及账号内可用 Claude 分组）；
  4. 按 `Claude Code` → `Claude 桌面版` → `Codex` 顺序验收一键配置、真实首条对话回复与一键恢复原配置（**严禁对承载当前 agent 会话的宿主 Codex 点击「关闭并继续」**；若 agent 跑在 Codex 内，关闭/重开 Codex 步骤交由用户桌面点击后由 agent 核对文件与 `auth.json` 未变）；
  5. 在本旧仓基于 `codex/online-catalog-20261102` 新建 `codex/test-pc-lite-20261130` 分支，提交**严格脱敏**的报告 `docs/test-reports/2026-11-30-test-pc-a-lite-1.0.1.md` 并在本文件顶部登记回执后推送。**当前新旧两仓均为 Public 公开仓，严禁提交任何邮箱、Key、JWT、完整配置或隐私路径。**

## pc-a：0.2.5-rc.1 Claude 原问题实机复测（2026-11-03）

回传分支 `codex/test-pc-025-20261103`，基于 `ffc32c699f0eb45d488669b86d9ac8675735954c`。测试时程序文件、原生版本与界面均确认 0.2.5-rc.1；无应用源码修改。

- 两个 Claude 入口的实际分类、选组和刷新通过：Desktop 全部6组/Code全部7组，Claude分类都只显示1个已知Claude组，没有未知组混入；选定已授权Claude组后都真实读取17个Claude模型，刷新不静默换类。
- Desktop 实际自动定位与用户给定 profile 路径一致；_meta已启用、两处3p、17个模型。12个客户端文件与28个原备份哈希不变，未点击配置写入。
- 本机39项前端测试、TypeScript、格式检查通过。真实会话仍走legacy目录回退；在线发布即时生效、异常远端改类、真实客户端新回复和完整五客户端验收未通过本轮补齐。
- 备份时0.2.4-rc.2、观察时已是0.2.5-rc.1，但本轮未完整记录升级触发和安装链，不计完整升级验收；没有重复安装。最终已正常启动0.2.5-rc.1并关闭测试调试端口；未停止Codex/Claude。
- [实机报告](docs/test-reports/2026-11-03-test-pc-a-025-claude-acceptance.md)与[脱敏证据](docs/test-reports/evidence/2026-11-03-pc-a-025-claude-acceptance.json)。前次分类源码修复已在发布程序中实际生效，主电脑无需重复修复同一问题。

## 在线目录候选 0.2.5-rc.1（2026-11-03）

当前开发分支 `codex/online-catalog-20261102`，客户端运行时代码固定于 `c19416b7e76c6874c5e2a434ada8147126f5fd7a`。已整合下方 pc-a 分类修复，增加在线分类与目录消费。配套服务端候选为 `0.2.16-soloapi.115`，已暂存但尚未激活。官网测试更新源已切换 0.2.5-rc.1，公开下载哈希与签名已复核；安装包、校验值与上线状态以 [本轮交接说明](docs/RELEASE-TEST-0.2.5.md) 为准。

- 新服务端提供已授权分组、原始模型 ID、分类与兼容目标；未知别名不再归为 GPT。管理员可预览、发布、回退规则。
- 助手进入配置向导或刷新时读取。模型大类与推荐等数据可在本版基础上在线调整；配置文件格式、原生协议适配和进程定位仍通过签名升级。
- 只有集合接口 404 可使用旧版目录流程；缓存只供查看。真正写配置前仍核对实时分组授权、实际 Key 模型列表、目标退出与已确认路径。
- 测试机从本分支创建自己的 `codex/test-pc-*` 分支回传。新版本原生客户端验收均从 NOT_RUN 开始，继续保留承载会话的 Codex。两个 Claude 可使用测试账号可用的 Claude 分组。
- 测试机可先从右上角“检查更新”升级并验收分类修复；不需要测试机部署服务端，不索取或分享真实 Key。配套服务端上线后再验收完整在线闭环。

## 备用机 pc-a：Claude 小分组筛选修复与配置核对（2026-11-02）

回传分支：`codex/test-pc-claude-groups-20261102`，基于已回传的 `7483d3e570f15fb689bbbc2093e5241e291188ce`。当前实装仍是 0.2.4-rc.2，本轮没有替换用户程序或改写真实客户端配置。

- 已复现并修复：空模型列表被计入全部分类；所选组刷新后没有当前分类模型时静默切类；`anthropic/claude-*` 被误归为 GPT。未知模型组在全部分组中保留并标注待核验，混合组按实际模型保留。
- 34 项前端测试、TypeScript、格式检查及 renderer 构建通过；未改原生协议/授权逻辑、未构建或安装新的 Windows 包。需要主电脑整合后用更高版本签名发布并验证安装版。
- 用户指出的 `Claude-3p/configLibrary/7bbf6154-6b71-4baa-9394-1ce05936948c.json` 与固定 PROFILE_ID 一致；本机 _meta 已启用、两处 deploymentMode=3p，17 个 Claude 模型，密钥字段存在但未输出。没有发现路径问题，真实新回复本轮未测。
- [本轮报告](docs/test-reports/2026-11-02-test-pc-a-claude-groups.md)及[脱敏摘要](docs/test-reports/evidence/2026-11-02-pc-a-claude-groups.json)。没有重新抓取当前账号所有远端组，不能把前端回归当作全组调用验收；未关闭承载会话的 Codex。

## 备用机 pc-a 已完成真实更新验收（2026-11-02）

回传分支：`codex/test-pc-update-024-20261102`，基于本交接提交 `b3444312b22e7600ca071f443d2270aa8f018231`。实机从原 0.2.2 测试版覆盖安装 0.2.4-rc.1，再通过实际“立即更新”升级为 0.2.4-rc.2；安装器自动重开、手动检查当前最新均通过，无应用源码修改。基础版源码 `c05e14a1e9e4c435f434ae45b80fd27d8f495e1d`、升级版运行时代码 `1df96dd8661805ccb3e0a6e047d9687ad7b7f223` 与下方发布包相同。

- 首次自动检查曾网络失败，手动重试成功；暂不更新后仍有入口，关闭助手重开再次提示。未掩盖首次失败。
- 升级后 1 个账号、3 条接入记录稳定字段与授权分组一致，真实已登录查询成功；12 个目标客户端文件及 28 个原有备份 SHA256 不变。
- vault.json 整体哈希变化仅来自重新加密迁移标记，整个凭据元数据与自动解锁设置一致；没有输出或复制密钥进入报告。
- 始终保留承载会话的 Codex；最终已清除测试 WebView 参数、关闭调试端口，以普通用户正常启动 rc.2。独立旧品牌 SoloAPI Connect 安装残留未清理。
- 完整报告与包/程序摘要见 [pc-a 实机更新验收](docs/test-reports/2026-11-02-test-pc-a-in-app-updates.md)，[脱敏证据](docs/test-reports/evidence/2026-11-02-pc-a-updater-summary.json)。最终回传 SHA 见该分支提交及测试机回执。
- 本轮只补齐更新安装闭环；五客户端最终候选的完整模型、回复、工具与恢复仍按 0.2.3 清单补测，WorkBuddy 5.9.x 仍待适配；不据此全量上线。

## 最新任务：软件内更新（2026-11-02）

当前分支 `codex/in-app-updates-20261102`。更新通道已经上线，基础版源码 `c05e14a`，升级版运行时代码 `1df96dd`；后续提交补充测试类型修正、构建脚本与交接证据。

1. 测试机先从普通 Windows 桌面覆盖安装一次 [0.2.4-rc.1 更新基础版](https://susuantoken.com/downloads/connect/releases/0.2.4-rc.1/SusuanToken-0.2.4-rc.1-windows-x64-setup.exe)。SHA256：`4514b699e976b1d169cd5df9c00cf0fa282bcfbd9e8a8dd3b4f8496e0cde0177`。不要卸载清理已有账号、接入记录或备份。
2. 启动后应发现 0.2.4-rc.2。先点“暂不更新”，确认右上角仍有新版本入口；关闭整个助手并重开，应再次提示。
3. 点“立即更新”，核对下载进度、安装后重开、右上角版本为 0.2.4-rc.2、手动检查显示当前最新，以及账号/接入/备份保留。升级包 SHA256：`78901039dd08b665f9637f53618192ec7ccf7d58dead33215707c953a7b7e797`。
4. 主电脑已完成 30 项前端、75 项接入原生、7 项更新服务回归、两个尺寸的实际浏览器界面检查、两版标准 Release/NSIS 和更新签名校验；还用 Tauri 更新器读取真实公网清单、下载并验签、确认篡改拒绝。主电脑没有执行真实安装替换，不能把这些结果写成测试机升级已经通过。
5. 详细说明与证据见 [软件内更新](docs/APP-UPDATES.md) 和 [本轮报告](docs/test-reports/2026-11-02-in-app-updates.md)。接入功能尚未完成的验收仍按 [0.2.3 清单](docs/RELEASE-TEST-0.2.3.md) 继续；WorkBuddy 5.9.x 仍未适配，两个 Claude 已获用户许可选择账号内可用 Claude 分组。

源码和版本记录仍在私有 GitHub 仓库；软件检查/下载更新通过官网公开静态通道，不需要 GitHub 登录。网站原默认下载保持 0.2.0，本轮未把候选版切为全量正式下载。

## 0.2.3 接入候选交接记录（历史基线）

更新日期：2026-10-29。主电脑已整合 pc-a 分支最新提交 `08cbae6`，当前候选为 0.2.3-rc.1，主要补齐单账号、Claude 协议权限门禁与检测提示恢复。源码提交 `1666a414a6b6633e9b9163352cc429f25a1d9bf9`，交接文档提交可以更晚。备用机继续按 [0.2.3 验收清单](docs/RELEASE-TEST-0.2.3.md) 验收。022 的 WorkBuddy 5.8.3 / DSH 闭环记录保留，不能扩大为本版五客户端全部通过。

2026-10-29 用户指定后续使用 ChengFlow798 账号，已接收仓库转移。GitHub 核验 owner 为 ChengFlow798，仓库 ID 1427864401 保持不变，账号有 ADMIN 权限，仓库仍为私有，GitHub Actions 仍禁用。两份历史 Release 的六个附件 ID、大小和摘要均保留，冻结分支与标签未改变。主电脑 origin 已更新为下方地址；备用机也更新本仓 origin，后续访问和终端认证均使用 ChengFlow798。此前离线包中的旧地址属于历史快照，接手后按本文件当前地址更新。[GitHub 仓库转移说明](https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository)。

## 固定本轮版本

| 项目 | 当前值 |
|---|---|
| 当前私有仓库 | https://github.com/ChengFlow798/soloapi-connect |
| 交接分支 | `codex/release-single-account-20261029` |
| 候选程序源码提交 | `1666a414a6b6633e9b9163352cc429f25a1d9bf9` |
| 安装包 Release | [`v0.2.3-rc.1`](https://github.com/ChengFlow798/soloapi-connect/releases/tag/v0.2.3-rc.1) |
| 安装包文件名 | `SusuanToken-0.2.3-rc.1-windows-x64-setup.exe` |
| 安装包 SHA256 | `3cde570d3ba93144e35494c0bff4ea987fec61eda5a28792beafad0f14c0e4bf` |
| 安装包大小 / 签名 | 8,292,225 字节 / NotSigned |
| 当前阶段 | pc-a 第一轮报告已整合；单账号发布候选待最终实机验收；尚未全量正式发布 |

本交接文档的提交可以晚于候选程序源码提交。后续文档提交不会自动改变上面的安装包；若程序源码发生变化，需更新版本、重新构建并明确新的提交与哈希，不把旧安装包当作新代码验收。

## 接手顺序与待测项目

1. 记录 git status、分支、HEAD 和远程地址，保留已有工作。按 GETTING_STARTED.md 下载固定候选并核对哈希；未准备编译工具也可先测试安装包。
2. 阅读 AGENTS.md、CODEX_TASK.md、docs/RELEASE-TEST-0.2.3.md 与 docs/test-reports/2026-10-29-test-pc-a-0.2.2.md。记录实际安装版本与本轮新证据，不沿用旧候选通过结论。
3. 从本次接到的交接提交建立独立 `codex/test-pc-*` 分支。依 REPORT_TEMPLATE.md 新建带日期和机器代号的报告，所有实机项目从 NOT_RUN 开始。
4. 分别测试 Codex、Claude Code、Claude Desktop、WorkBuddy、官方 DeepSeek Harness：真实安装/目录识别、Release 退出门禁、完整模型菜单、首条回复、所测页面支持的文件工具调用、恢复及重开。按发布候选验收文档处理版本与协议限制。
5. GPT 真实调用使用「⭐GPT-企业级pro⭐【推荐】」及该组实际授权目录，不硬编码组 ID。用户于本轮明确允许两个 Claude 选择账号中可用的 Claude 分组，无需再次等待指定名称；如实记录该组和实际模型，不把 Claude 组结果写成 GPT 组通过。
6. 测试机可按已授权范围准备依赖和官方客户端。先备份已有配置；不结束承载当前会话的 Codex。真实账号由用户在软件中登录，登录状态、Key、完整配置和数据库不提交。
7. 有失败就记录复现、修复与复测；程序修复后用新版本安装包，保留本次原候选。回传报告中分别列五客户端结论和仍未测项。

## 在线交接：Git 同步源码、文档与报告

首次接手在备用机安装 Git for Windows 和 GitHub CLI。由用户完成 GitHub 浏览器授权，然后让 agent 在它实际运行命令的终端验证：

```powershell
gh auth login --hostname github.com --git-protocol https --web
gh auth setup-git --hostname github.com
gh api user --jq .login
gh repo view ChengFlow798/soloapi-connect --json url,viewerPermission
```

本项目使用用户指定的 ChengFlow798 账号；若 CLI 已保存多个账号，先用 `gh auth switch --hostname github.com --user ChengFlow798` 选择，再核实登录名。浏览器、Codex/ChatGPT 和 GitHub CLI 的登录状态需要分别核实。私有仓库未正确认证时可能返回 404；终端授权成功后用 Git / gh 拉取，普通网页抓取不等于有仓库权限。若仍失败，回传失败命令及脱敏错误，不回传 token。[认证与 404](https://docs.github.com/en/rest/using-the-rest-api/troubleshooting-the-rest-api#404-not-found-for-an-existing-resource)、[Git 使用 gh 凭据](https://cli.github.com/manual/gh_auth_setup-git)。

新目录克隆：

```powershell
git clone --branch codex/release-single-account-20261029 https://github.com/ChengFlow798/soloapi-connect.git SoloAPI-Connect
Set-Location .\SoloAPI-Connect
git rev-parse HEAD
Get-Content .\HANDOFF.md
```

已有仓库则先检查未提交改动，再 fetch、切换交接分支、`git pull --ff-only`。不要在尚未回传的测试分支里直接拉另一条分支覆盖现场。安装包另按 GETTING_STARTED.md 的固定 Release 下载，不能仅运行 git pull 就宣称程序已更新。

备用机从接到的交接版本开始新分支，以下日期按实际测试日替换；同名分支已存在时先核实用途，不覆盖：

```powershell
git switch -c codex/test-pc-023-20261029
```

完成后按具体文件选择提交，回执写清分支、提交号、报告路径、实际测试源码和安装包 SHA256，再推送自己的分支。主电脑 fetch 后审阅报告和差异，按需整合修复，不自动合并 main。只有报告变化也可正常提交。两台电脑同时工作时，不同时推同一条分支。

每次开始接手、完成一轮修复或测试后同步一次。Git 不传递聊天历史，也不会自动唤醒另一台尚未运行任务的 agent；对方继续工作时先 fetch 和阅读本文件及新报告。需要讨论单个故障时可以使用 GitHub Issue，但当前交接不依赖 Issue，也未配置定时轮询。[GitHub Issues 的任务与故障跟踪](https://docs.github.com/en/issues/tracking-your-work-with-issues/learning-about-issues/about-issues)。

## GitHub 不通时：离线 Git bundle

可以把离线交接 ZIP 通过 U 盘、局域网或自己的文件传输工具交给备用机。包内应有 `SoloAPI-Connect.bundle`、本轮安装包、SHA256SUMS.txt、START-HERE.md 和 verification.json。只传递项目与候选，不复制主电脑的用户目录或凭据。Git bundle 可由 Git 直接克隆，也可把备用机报告和修复带回主电脑。[Git bundle 官方说明](https://git-scm.com/docs/git-bundle)。

在解压目录中，先按 START-HERE.md 核对哈希，目标源码目录应不存在：

```powershell
git clone --branch codex/release-single-account-20261029 .\SoloAPI-Connect.bundle SoloAPI-Connect
Set-Location .\SoloAPI-Connect
Get-Content .\HANDOFF.md
git remote set-url origin https://github.com/ChengFlow798/soloapi-connect.git
git switch -c codex/test-pc-023-20261029
```

设置远程地址不需要联网；离线测试可继续，联网后再按上面的 GitHub CLI 流程授权并推送。bundle 仅是创建时的快照，主电脑后续更新需要重新传递 bundle 或联网 fetch。已有源码目录时另建新目录，或让 agent 检查后用 git fetch 导入，不覆盖未提交工作。

完成测试后先按具体文件提交。不能在线推送时，在测试仓库生成回传包，输出文件放在仓库外：

```powershell
git bundle create ..\test-pc-reply.bundle codex/test-pc-023-20261029
Get-FileHash ..\test-pc-reply.bundle -Algorithm SHA256
```

回传 bundle、其 SHA256、报告路径与分支名。主电脑收到后先验证并导入为远程参考，不直接覆盖当前工作：

```powershell
git bundle verify '实际回传包的完整路径'
git fetch '实际回传包的完整路径' 'refs/heads/codex/test-pc-023-20261029:refs/remotes/test-pc/codex/test-pc-023-20261029'
git log -5 --oneline refs/remotes/test-pc/codex/test-pc-023-20261029
```

代码块中的日期、路径均以实际回执为准。新安装包、原始日志与测试数据留在忽略目录，需要交付时单独提供并脱敏；本交接不改变生产站点或仓库可见性。

## 备用机 pc-a 阶段回执（2026-10-29）

已从 ca309aaacc4bf95479bd180865eec75a9a1a8baf 建立独立 codex/test-pc-021-20261029，原始 0.2.1 安装包哈希匹配。完成宿主外安装、五客户端真实定位与运行写入保护、Code 中文/空格路径、卸载重装保留数据；22 项界面测试、TypeScript、15 项受控进程样本、脚本语法、rustfmt 和前端构建通过。应用源码未修改。

账号会话失效，等待用户在速算通重新登录。完整模型菜单、首条回复、文件工具和同步后恢复仍 BLOCKED/NOT_RUN。当前 Codex 不会被结束。报告：docs/test-reports/2026-10-29-test-pc-a-0.2.1.md；脱敏机器证据：docs/test-reports/evidence/2026-10-29-pc-a-021-summary.json。主电脑请 fetch 该独立分支阅读，不将本阶段报告当作正式验收通过。

## pc-a 0.2.2 续测与上线评估（整合前的阶段记录）

当前回传分支 codex/test-pc-021-20261029，提示修复源码 218852fe79c322ab09f57c6bb803924cbcecc78b，已构建并安装独立 0.2.2-test.20261029；原始 021 Release 未替换。新安装包 SHA256 8dc431bb3049e6893d9a293a5fbb170cc937cedb5255d38776d36e5c34c05b8e，本地保存、未发布。

查看 docs/test-reports/2026-10-29-test-pc-a-0.2.2.md 与 evidence/2026-10-29-pc-a-022-summary.json。WorkBuddy 5.8.3 与 DSH rc.3 的完整 11 模型、真实回复、文件工具和产品恢复通过；Code 写入后调用返回 403（组不允许 Messages），已恢复原配置；Desktop 指定组无兼容 Claude 模型。WorkBuddy 重开自动升级 5.9.3，当前适配器安全拒绝新版本。用户已完成登录，不再要求重复登录。Codex 当前宿主不可关闭。

下一优先级：分组协议兼容声明/选择过滤，用户指定 Claude 兼容组后补两个 Claude 测试，补 Codex 最终候选闭环，适配 WorkBuddy 5.9.x 或收窄首发范围，再做账号提示和更新分发收尾。用户请求上线差距评估；本轮只补充报告与回传，不改服务端、权限或网站。
