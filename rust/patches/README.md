# 打过补丁的依赖

`rust/Cargo.toml` 的 `[patch.crates-io]` 用这里的副本替换 crates.io 上的同名同版本 crate。每个副本只做下面写明的改动，其余文件与 crates.io 发布的原样相同（`Cargo.toml.orig`、许可证文件都保留）。升级 Slint 时先看新版本是否还需要补丁：版本号对不上时 cargo 会忽略补丁并给出警告，构建仍会成功，但三个包会各大约 2 MiB，液态玻璃也只剩模糊。

## parley_engine 0.12.0（Slint 的文字排版）

- **改动**：`src/analysis.rs` 里五处 `feature = "complex-scripts"` 改成 `feature = "dictionary-segmentation"`；`Cargo.toml` 新增 `dictionary-segmentation = []` 这个特性，没有任何地方开启它。
- **原因**：i-slint-core 1.19 在所有非 wasm 平台上无条件开启 parley 的 `complex-scripts`。这会把 ICU4X 的中日文分词词典和泰、老、高棉、缅文的 LSTM 模型链接进程序，在 zip 和安装程序里各占约 2.2 MiB（三个发行包各 15 MiB 以内的体积目标）。
- **影响**：
  - 中文、英文的显示和换行不变。中文断行按 UAX #14 逐字进行，与浏览器一致。
  - 文本框里双击选词、Ctrl+方向键按词移动，中日文从“按词典分词”变为“逐字”。parley 自带这种情况的处理（UAX #29 WB999），wasm 版 Slint 一直是这样。
  - 泰、老、高棉、缅文（词之间没有空格）在长行里不会按词断行。本应用的界面没有这些文字。
- **验证**：在打包版里截图检查引导页长段声明、运行面板和设置页的中文换行。上游测试依赖 parley 仓库里的字体文件，副本里跑不了，所以 `rust/Cargo.toml` 用 `exclude` 把它排除在工作区之外。

## i-slint-backend-winit 1.19.1、i-slint-renderer-femtovg 1.19.1（Slint 的窗口后端和 GPU 渲染）

- **改动**：两个 `Cargo.toml` 里对 `i-slint-core` 的依赖都去掉 `svg` 特性。渲染器另有两处源码改动，都标了 `Lumi:`，没有设置参数时与原样相同：
  - 液态玻璃：新文件 `glass.rs` 保存参数，`itemrenderer.rs` 的 `blur_backdrop` 在模糊之后用它调 femtovg 的 `lens_path`（见下一节）。玻璃的底色是透明的，原样画不出阴影，画出来又会从玻璃下面透出来，所以 `draw_box_shadow` 给它按实色算阴影，再把玻璃所在的部分挖掉。
  - 把一帧切成两层（`glass::set_host`，只有 macOS 26 起用到）：系统自带的玻璃只能盖在画好的画面上，而玻璃上的字和玻璃下的页面在同一张画面里。有接收方时，从那块玻璃（底部的导航栏）开始画到另一张透明图（`part`），玻璃以外的部分画回窗口（`join`），玻璃上的内容读成一张图交给接收方（`picture`；两边用同一个圆角轮廓 `pane_path` 分开，圆角外的阴影只在窗口上画一次）。按上一帧的玻璃块数判断从哪块切开，数目变了就把这一帧重画一遍再显示（`lib.rs`）。
- **原因**：两者无条件打开 `svg`，会把 resvg / usvg / tiny-skia、WebP 和 GIF 解码器链接进程序。界面的图片全是编译进去的 PNG，图形用 Slint 的 `Path` 画。
- **影响**：`@image-url` 不能用 SVG 文件（会显示不出来），需要时先转成 PNG 或改用 `Path`。
- **验证**：`cargo tree -p xxt-desktop -e normal,no-proc-macro -i resvg` 没有结果；打包版里图标、启动动画、设置页照常显示。

## femtovg 0.28.0（GPU 绘制）

- **改动一，透镜**：`Canvas::lens_path` 和 `Lens`（`src/filters.rs`、`src/renderer/params.rs`、`src/renderer/opengl/main-fs.glsl` 的 `renderLens`）：把背景按圆角玻璃的形状折射，边缘按颜色散开，不画亮边。带 `Frost` 时先把背景画成重模糊的柔光（中间），再在边缘换成清楚的折射；下面是纯色时两者一样亮，看不出边框。着色器移植自 [Backdrop](https://github.com/Kyant0/AndroidLiquidGlass)（Copyright 2025 Kyant，Apache-2.0），安卓版直接用这个库；`xxt-core/src/glasspane.rs` 是同一套公式的 CPU 版，给 iOS 26 以下和鸿蒙用。三处的参数要一起改。`Lens::drop` 是导航条里按住和移动的水滴：两侧弯折、上下几乎不弯，按住时是一个圆顶：整颗是弧面，中间放大，越靠边收得越紧，到边缘正好是那里本来的画面（看不到外面），边缘变暗；程度由 `glass.rs` 从很小的模糊值（0.1～0.3 px）里读出，0.75 px 表示透明的底栏。
- **改动二，临时图片**：`src/transient.rs` 里一帧用过的临时图片留到下一帧，下一帧没用到才删除。原来每帧删掉重建，满屏玻璃时创建纹理和帧缓冲比全部绘制还慢（设置页约 40 帧，改后与不开玻璃一样约 230 帧）。内存上限不变，放不下新尺寸时先删上一帧留下的。
- **改动三，Mac 的文字**：`src/text.rs` 在 macOS 上不做字形微调（hinting）。系统自己从不这样做；开着时冬青黑体的小号“4”会缺下面一横。其他系统不变。
- **改动四，窗口缩放时的内存**：玻璃要读的那块屏幕画面原来复制到一张和窗口一样大的纹理里（`copy_screen`），窗口每变一次大小就重建一张，玻璃的临时图片也按精确像素申请；显卡驱动会攒着删掉的纹理，连续改窗口大小能涨到 1 GB 以上（核显算在内存里）。现在只复制用到的那一块，尺寸都按 64 像素取整、留几张轮换（`opengl.rs` 的 `copy_size`、`filters.rs` 的 `blur_fill`）。贴着屏幕右边或上边时仍用精确尺寸，否则边上会读到屏幕以外的内容。画面与原来相同。
- **验证**：`femtovg` 自带的测试。副本里没有上游仓库的字体文件，要在另一份拷贝里放上 `examples/assets/` 的字体再运行 `cargo test --lib`。
