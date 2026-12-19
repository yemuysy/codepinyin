pub const HELP:&str=concat!(
    "CodePinyin ",env!("CARGO_PKG_VERSION")," · 小狼毫离线全拼方案 / Offline Pinyin profile for Weasel\n",
    "codepinyin check    --user <USER> --shared <DATA>\n",
    "codepinyin install  --user <USER> --shared <DATA>\n",
    "codepinyin rollback --user <USER>\n",
    "USER 为已有的 Rime 用户资料目录，DATA 为小狼毫的 data 目录。只接受本地绝对路径。\n",
    "USER is the existing Rime user folder. DATA is Weasel's data folder. Use local absolute paths.\n",
    "check 只读。install 只新增独立方案，启用由你决定。回退前请先切回原方案，取消勾选 CodePinyin。\n",
    "Check is read-only. Install only adds a profile. Switch back and deselect CodePinyin before rollback."
);
pub const PATH:&str="请指定已有的本地绝对路径，勿使用网络位置、链接或上级跳转。 / Use an existing local absolute path without links or parent traversal.";
pub const USER: &str =
    "用户和共享目录必须分开，且不能彼此嵌套。 / Use separate, non-nested user and shared folders.";
pub const IO: &str =
    "无法安全读写指定文件。请检查权限与目录后重试。 / Check folder access and retry.";
pub const BASE:&str="缺少默认配置或朙月拼音词典源文件。请选择含 default.yaml 和 luna_pinyin.dict.yaml 的小狼毫 data 目录。 / Select Weasel data containing default.yaml and luna_pinyin.dict.yaml.";
pub const OPENCC:&str="请检查 opencc/t2s.json 和其中引用的本地简化字转换文件。 / Check opencc/t2s.json and its local conversion files.";
pub const CUSTOM:&str="同名方案、专属补丁或用户目录中的词典覆盖存在。请先人工核对，不会覆盖。 / A conflicting profile, patch or local dictionary override needs manual review. No overwrite.";
pub const MATCH: &str =
    "检测到相同版本。未改动。 / Matching version already present. Nothing changed.";
pub const READY:&str="依赖文件可用，未安装。完整部署仍需客户端验证。 / Required files present. No installation performed. Verify deployment in the client.";
pub const DONE:&str="已新增 CodePinyin。请在小狼毫「输入法设定」中保留原方案、勾选 CodePinyin 并重新部署。 / Added CodePinyin. Keep your original profiles, select CodePinyin in Weasel settings, then redeploy.";
pub const MISSING:&str="未找到此工具安装的原样文件。为保护数据，已停止回退。 / Rollback stopped. Only unchanged files installed by this tool qualify.";
pub const RESTORED: &str =
    "已移出方案，保留副本。请重新部署。 / Profile removed. Redeploy now. Backup";
