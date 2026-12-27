# librime-octagram-rs

Octagram 的 Rust 算法核心与两套原生 librime ABI 适配层。基于
[lotem/librime-octagram](https://github.com/lotem/librime-octagram) 和
[amzxyz/librime-evo-octagram](https://github.com/amzxyz/librime-evo-octagram)
的实验，索引访问使用 [yada-evo](https://crates.io/crates/yada-evo) 0.8.0。

## 目录

- src/core/：纯安全 Rust 算法层，负责编码、模型校验、索引查询、评分；禁止 unsafe。评分的 official 和 EVO 实现在 scoring/ 下独立组织。
- src/ffi/：共享 C ABI 边界，负责裸指针校验、借用及返回值转换；各内核专用入口独立组织。
- platform/official/：原版 librime 的 C++ ABI 适配。
- platform/evo/：EVO 内核的 C++ ABI 适配。
- tests/：前一轮 ABI 和查询比对的测试驱动源码（Linux 专用测试依赖原内核）。
- licenses/：第三方许可证。

原实验保留 C++ 原生 Darts-clone 建模器；本次目录与构建迁移不改变
建模器、模型格式或 ABI。官方与 EVO 适配器必须分别使用对应内核的
源码、构建配置和依赖，不可交叉链接。

## 上游基准

platform 下的文件是基于以下固定提交修改的适配层，并非未经修改的
上游快照。后续同步应以对应提交为起点，审查上游变更、更新适配层，
并分别执行 ABI、模型和评分回归测试。

| 适配层 | Octagram 上游基准提交 | Linux ABI 对照使用的 librime 提交 |
| --- | --- | --- |
| official | [lotem/librime-octagram@57d18b9](https://github.com/lotem/librime-octagram/commit/57d18b9f58e5284bd891d559f6bdd16cf60341e9) | [rime/librime@d729270](https://github.com/rime/librime/commit/d7292702c7177d080fca037bb372146c5fb4df5b) |
| evo | [amzxyz/librime-evo-octagram@92ecea5](https://github.com/amzxyz/librime-evo-octagram/commit/92ecea510ddf80db8aa12ccf667edaef7e10ffe3) | [amzxyz/librime-evo@65e34c7](https://github.com/amzxyz/librime-evo/commit/65e34c72fe11f4c3f5e617ba7dbf3565604799dc) |

Rust 索引访问固定使用 yada-evo 0.8.0（Cargo.lock 记录依赖版本）。
更新上游基准不应直接覆盖 platform 中已接入 Rust 的部分。

## 许可证

新增代码采用 Apache-2.0 OR MIT 双许可；原 Octagram 的 BSD-3-Clause
版权声明和条件保留。见 LICENSE.md。

## 构建

Xmake 3.1+ 是项目入口；Cargo 由 Xmake 调用以构建锁定的 Rust 依赖。
Rust 核心支持 Rust 1.85+；C++ 适配层必须使用与宿主匹配的编译器及 ABI。

仅构建并测试 Rust 核心：

```sh
xmake f -m release --adapter=none
xmake
xmake build octagram-core-test
xmake build octagram-core-ffi-test
xmake run octagram-core-ffi-test
```

### 条件编译

Cargo 的 official 与 evo features 可以独立或同时启用；公共编码、模型
校验及索引查询不受影响。Xmake 自动映射：

| Xmake 参数 | Cargo features |
| --- | --- |
| --adapter=none | official, evo |
| --adapter=official | official |
| --adapter=evo | evo |
| octagram-core-test 目标 | official, evo（始终） |

不同组合的 Cargo 构建缓存分别存放。调试时也可以直接运行
`cargo test --no-default-features --features official` 或
`cargo test --no-default-features --features evo`；Cargo 默认启用两者。
不启用任何 feature 时仅构建公共核心与公共 FFI。

构建官方 ABI 适配（将路径替换为匹配的内核源码、生成的配置头和
依赖头文件；Linux/macOS 必须使用同一 C++ ABI 的 librime 动态库）：

```sh
xmake f -m release --adapter=official --rime_source=/path/to/librime --rime_build=/path/to/librime/build --boost_include=/path/to/boost/include --rime_libdir=/path/to/librime/build/lib
xmake
```

EVO 使用相同命令，将 adapter 改为 evo，并指定匹配的 EVO 内核与
依赖，而不是官方内核。Linux 的 GNU 导出表保留原实验的限制；跨
平台 ABI 必须针对相应内核验证。

Linux 共享插件默认启用链接器段回收（--gc-sections），仅移除未引用的代码
和数据段。需要保留这些段用于对照时，可配置 --gc_sections=n；该选项不影响
Windows 静态适配器、macOS 或 Unix 静态嵌入。

Windows 的 librime 当前采用合并插件方式，因此默认生成
octagram-official.lib 或 octagram-evo.lib 静态 ABI 适配，以及
octagram_query_core.lib；宿主链接时需同时链接这两个库，并且
使用匹配的 MSVC、架构和静态 CRT。如内核需要额外头文件（例如 glog），可通过 --dependency_include 指定。
若在 Unix 上需要静态嵌入，
可配置 --adapter_linkage=static。静态库本身不是可以直接替换
rime.dll 的插件。

## 初始迁移验证

Windows x64 / MSVC 2022：Xmake Release 构建 Rust 核心、official 静态
适配和 EVO 静态适配均成功。official 使用本机 Rabbit 内核（02c84f3f0d7bd51fbb43db8d69944f3fb5e9aea0）生成的头；
EVO 使用上述钉住的内核源码及不启用日志的编译专用配置头，仅验证
源码编译和归档。Rust 1.85 与 Xmake Release 的 4 项单元测试（含 FFI 与安全核心评分逐位对照）、C++ 调用 Rust 静态库的
编码与输入校验 FFI 冒烟测试、严格 Clippy 均通过。未对 Windows 进行载入及逐位评分 ABI 对照，也未在
此次迁移中验证 Unix shared 目标；此前 Linux 对照结果保留在原实验目录。

条件编译复验：Windows x64 / MSVC 2022，Rust 1.85 的公共、official、EVO
及双 feature 四种组合分别通过 3、4、4、4 项测试，四种组合严格 Clippy
均通过。Xmake 的 official、EVO、none 三种 Release 构建及 official/EVO
的 C++ FFI 冒烟测试通过；检查 Rust 静态库定义的 rime_octagram_* 符号，
三种模式分别含 7、8、9 个入口，且切换回 official 后仍仅含 7 个入口。

## EVO 精确搭配优化

EVO 的私有 GrammarConfig 缓存不可变的模型分区视图，随 Octagram 持有的
GramDb 生命周期使用；不改变公开 C++ 类布局或模型格式。精确匹配按需借用
分区，将两个分别受音节长度约束的输入编码到同一个栈缓冲区，不再构造字符
边界表。保持所有访问边界检查，未修改 yada-evo。

Linux x64 / AMD EPYC 9V74，GCC 14.2、Rust 1.85.1，万象 LTS 七分区 DLM。
同一模型、同一宿主，交替进程取每进程 9 轮查询中位数；精确搭配 9 组进程，
其余 5 组。耗时（ns/次查询）如下：

| 场景 | EVO 原版 | 优化前 Rust | 优化后 Rust |
| --- | ---: | ---: | ---: |
| 精确搭配 | 225.612 | 252.487 | 215.256 |
| 全分区 | 1728.096 | 1663.205 | 1645.224 |
| 前文调频 | 1013.929 | 960.252 | 962.988 |
| 单分区 | 172.030 | 185.083 | 167.686 |

精确搭配耗时降低 14.75%，9 组配对中 8 组快于优化前、6 组快于原版。
四个 EVO 场景共 261,400 次评分逐位一致，本轮原生 146 个导出符号完全一致。
云机负载存在波动，百分比不能直接等同端到端输入法延迟。
