# test-pc-a：Claude 小分组筛选与 Desktop 配置路径核对

日期：2026-11-02。回传分支：`codex/test-pc-claude-groups-20261102`，起点 `7483d3e570f15fb689bbbc2093e5241e291188ce`。当前实装版本仍为 **0.2.4-rc.2**，程序摘要 `860feae306eca4c058e47157c6c09ffd307561fa25f412f14ac2ef08abf2627f`。本轮修改前端源码并完成回归，没有安装新程序或改写用户的 Claude 配置。

结论：小分组分类存在可复现的显示问题，已在本分支修复源码；用户指出的 Claude Desktop 网关配置路径及其磁盘启用关系核对正确。两项结论不能扩大为所有远端分组、模型调用或新版安装包已经实机通过。

## 分组问题与修复

| 问题 | 原行为 | 本分支修复 |
|---|---|---|
| 无模型信息的组混入大类 | `!g.models.length` 同时放行到 GPT、Claude、国产、Gemini/Grok，并计入每个分类数量 | 只按已知模型归类；未知组在“全部可用分组”保留并标注“模型待核验”，有说明引导按需读取 |
| 读取后静默切换分类 | 用户选 Claude，实际返回的模型没有 Claude 时，代码自动把分类切到首个返回模型的大类 | 更新目录、清除本次选择并明确提示该组当前没有 Claude 模型；保留用户原先选中的大类 |
| 带命名空间的 Claude 误分类 | Desktop 接受的 `anthropic/claude-*` 没有命中前端 `^claude-`，落入 GPT 默认分类 | 仅分类比较时识别 `anthropic/` 前缀；不改变真实模型 ID |

小分组名称不是模型能力的唯一依据。一个混合分组若实际包含 Claude 模型，保留在 Claude 类下是合理的；修复没有按分组名称强行屏蔽混合组，也没有改变原生协议权限与目标客户端过滤。未知组不会因切换分类而自动申请 Key，仍由用户明确选中后读取。

本轮没有重新读取当前登录账号的全部实时远端目录，也没有逐组创建 Key 或发送模型请求。问题依据当前安装版对应源码和受控目录的前端回归确认；不能据此声称具体某个远端分组的全部模型均可调用。

## Desktop 文件核对

用户给出的文件对应：

`%LOCALAPPDATA%\Claude-3p\configLibrary\7bbf6154-6b71-4baa-9394-1ce05936948c.json`

- `7bbf6154-6b71-4baa-9394-1ce05936948c` 与 `src-tauri/src/claude_desktop_config.rs` 的固定 `PROFILE_ID` 一致，是本软件创建的第三方网关接入方案标识。
- 宿主外只读核验：该文件存在，`configLibrary/_meta.json` 的 `appliedId` 指向此 ID，`entries` 中也存在对应项。
- `%LOCALAPPDATA%/Claude/claude_desktop_config.json` 与 `%LOCALAPPDATA%/Claude-3p/claude_desktop_config.json` 的 `deploymentMode` 均为 `3p`。
- 配置为 gateway/bearer，密钥字段存在但未输出；模型列表共 **17 个**，均为 Claude 前缀。没有在报告中保存密钥或完整配置。
- 观察到 Claude Desktop 主进程，版本 **3.1623.0**，没有发现自定义 `--user-data-dir` 启动参数。本轮核对的是磁盘配置启用链，没有读取运行中客户端的全部内存状态，也没有发送新的对话，首条回复记为 **NOT_RUN**。

因此，此路径本身没有发现错误，无需为解决分类显示问题移动或删除该配置文件。本轮没有退出或重启 Claude、速算通或承载会话的 Codex。

## 检查结果

| 检查 | 结果 | 边界 |
|---|---|---|
| 修复前回归 | 20 PASS / 4 FAIL | 两个相关套件；四个新增用例准确复现空列表、未知组标识、静默切类、前缀识别问题 |
| 修复后前端回归 | 34 PASS / 0 FAIL | 执行回归脚本使用的五个 SoloAPI 前端套件，包含两个 Claude、混合组、按需读取和原有更新/账号/位置测试 |
| TypeScript | PASS | `tsc --noEmit` |
| 修改文件格式 | PASS | Prettier check |
| 前端生产构建 | PASS | Vite renderer build；不等于 Windows 安装包构建 |
| Desktop 本机配置链 | PASS | 宿主外读取固定文件、两处模式与启用指针，未写入 |
| 原生测试 / 新安装包 / 安装修复后实机 UI | NOT_RUN | 未改 Rust；本轮没有构建或安装新 Windows 包 |
| 所有远端组权限、真实模型回复 | NOT_RUN | 没有扩大认证和付费调用范围 |

适用的 `scripts/run-regression.ps1` 前端检查已执行；原生和安装包阶段留待主电脑整合后按新版本验收。原有依赖由本机已准备目录复用，两个工作区 `pnpm-lock.yaml` SHA256 一致，没有改锁文件或应用版本号。

脱敏证据：[分类与配置摘要](evidence/2026-11-02-pc-a-claude-groups.json)。原始本地结果位于忽略目录 `test-results/claude-groups-20261102/`。源码、测试、报告和 HANDOFF 按文件提交至独立分支，回传提交号由本轮完成回执给出。

主电脑下一步：审阅并整合此修复，使用更高版本号生成签名更新包，再在安装版中复测分类及实际分组。**当前这台电脑上的 rc.2 尚未包含本次源码修复。**
