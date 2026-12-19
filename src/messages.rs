pub const VERSION: &str = concat!(
    "CodePinyin ",
    env!("CARGO_PKG_VERSION"),
    " · Rime 方案 / Schema 0.1.0"
);
pub const HELP:&str=concat!(
    "中文全拼，半角英文标点。离线工具仅在调用时运行。 / Offline Chinese Pinyin with ASCII punctuation. Runs on demand.\n",
    "codepinyin guide | --version\n",
    "codepinyin check    --shared <DATA>\n",
    "codepinyin check    --user <USER> --shared <DATA>\n",
    "codepinyin install  --user <USER> --shared <DATA>\n",
    "codepinyin rollback --user <USER>\n",
    "先用 check 只读核对共享资料 DATA，再加已有的用户目录 USER 检查冲突。核对无误后单独运行 install。\n",
    "First check the shared DATA folder. Add the existing USER folder to check conflicts. Both checks are read-only. Run install separately.\n",
    "若词典启用预设词汇，请核对共享目录下的 essay.txt。 / Preset vocabulary requires essay.txt in DATA.\n",
    "两个本地绝对路径须分开且无链接。工具不会自动查找、注册、切换输入法或修改个人设置。\n",
    "Choose separate local absolute paths without links. No automatic scans, keyboard registration, switching or preference changes.\n",
    "回退前请先切回原方案，并在宿主中取消启用 CodePinyin。\n",
    "Before rollback, switch back and deselect CodePinyin in your Rime client."
);
pub const WINDOWS:&str="Windows · 小狼毫 / Weasel\n在小狼毫菜单核对用户文件夹，DATA 为安装包的 data 目录。安装后在「输入法设定」勾选新方案并重新部署。\nLocate the user folder in Weasel and the separate data folder. Select CodePinyin in Weasel settings and redeploy.";
pub const MACOS:&str="macOS · 鼠须管 / Squirrel\n核对鼠须管用户资料和共享资料的实际路径。存在链接时请先核对原目录。仅在宿主添加 codepinyin 并重新部署。\nVerify Squirrel user and shared data locations. Use physical paths. Add codepinyin in the host and redeploy.";
pub const LINUX:&str="Linux · Fcitx 5 Rime / IBus Rime\n按当前宿主核对目录。仅有编译词库、转换文件分散或含链接时预检可能失败。加入 codepinyin 后在宿主重新部署。\nConfirm host-specific paths. Split, linked or compiled-only data may fail checks. Enable codepinyin in the host and redeploy.";
pub const OTHER: &str = "此系统未经验证。 / This operating system is untested.";
pub const OK: &str = "[通过 / OK]";
pub const REVIEW: &str = "[请检查 / Check]";
pub const SHARED_OK:&str="共享资料预检通过。尚未检查用户目录，请加 --user 后复查。 / Shared files passed. Repeat with --user to check conflicts.";
pub const PATH:&str="请指定已有的本地绝对路径，勿使用网络位置、链接或上级跳转。 / Use an existing local absolute path without links or parent traversal.";
pub const USER: &str =
    "用户和共享目录必须分开，且不能彼此嵌套。 / Use separate, non-nested user and shared folders.";
pub const IO: &str =
    "无法安全读写指定文件。请检查权限与目录后重试。 / Check folder access and retry.";
pub const BASE:&str="缺少默认配置或朙月拼音词典源文件。请选择含 default.yaml 和 luna_pinyin.dict.yaml 的共享目录。 / Select Rime data containing default.yaml and luna_pinyin.dict.yaml.";
pub const OPENCC:&str="请检查 opencc/t2s.json 和其中引用的本地简化字转换文件。 / Check opencc/t2s.json and its local conversion files.";
pub const CUSTOM:&str="同名方案、专属补丁或用户目录中的词典覆盖存在。请先人工核对，不会覆盖。 / A conflicting profile, patch or local dictionary override needs manual review. No overwrite.";
pub const MATCH: &str =
    "检测到相同版本。未改动。 / Matching version already present. Nothing changed.";
pub const READY:&str="依赖文件可用，未安装。完整部署仍需客户端验证。 / Required files present. No installation performed. Verify deployment in the client.";
pub const DONE:&str="已新增 CodePinyin。请保留原方案，手动启用并重新部署。 / Added CodePinyin. Keep the original profiles, enable CodePinyin manually and redeploy.";
pub const MISSING:&str="未找到此工具安装的原样文件。为保护数据，已停止回退。 / Rollback stopped. Only unchanged files installed by this tool qualify.";
pub const RESTORED: &str =
    "已移出方案，保留副本。请重新部署。 / Profile removed. Redeploy now. Backup";

pub const ESSAY:&str="朙月拼音需要共享目录中的 essay.txt 词频表。请核对缺失、空文件或格式异常，未写入。 / Luna Pinyin requires a valid essay.txt frequency table in the shared folder. Missing, empty or invalid data. Nothing written.";
pub const HEADER:&str="无法确认朙月拼音词典依赖。请选择带标准头部的 luna_pinyin.dict.yaml，暂不支持拆分或自定义格式。 / Cannot verify Luna dependencies. Use the standard luna_pinyin.dict.yaml header. Split or custom headers need manual review.";
