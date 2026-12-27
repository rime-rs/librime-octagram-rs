local function rust_triple(target)
    local arch = target:arch()
    local cpu = ({x64 = "x86_64", x86_64 = "x86_64", x86 = "i686", i386 = "i686",
                  arm64 = "aarch64", aarch64 = "aarch64"})[arch]
    assert(cpu, "unsupported Rust architecture: " .. tostring(arch))
    if target:is_plat("windows") then
        return cpu .. "-pc-windows-msvc"
    elseif target:is_plat("linux") then
        return cpu .. "-unknown-linux-gnu"
    elseif target:is_plat("macosx") then
        assert(cpu ~= "i686", "macOS 32-bit targets are unsupported")
        return cpu .. "-apple-darwin"
    elseif target:is_plat("bsd") then
        return cpu .. "-unknown-freebsd"
    end
    raise("unsupported Rust target platform: " .. tostring(target:plat()))
end

function build(target, operation)
    import("lib.detect.find_tool")
    local cargo = assert(find_tool("cargo"), "Cargo and the matching Rust target must be installed")
    local triple = rust_triple(target)
    local profile = is_mode("debug") and "dev" or "release"
    import("core.project.config")
    local adapter = config.get("adapter") or "none"
    local features = (operation == "test" or adapter == "none") and "official,evo" or adapter
    local variant = features == "official,evo" and "all" or features
    local targetdir = path.absolute(path.join(os.projectdir(), "build", "cargo", variant))
    local args = {operation, "--locked", "--manifest-path", path.join(os.projectdir(), "Cargo.toml"),
                  "--target", triple, "--target-dir", targetdir, "--profile", profile,
                  "--no-default-features", "--features", features}
    if operation == "build" then
        table.insert(args, "--lib")
    end
    local envs = {}
    if target:is_plat("windows") then
        envs = table.join(target:toolchain("msvc"):runenvs(), {
            CARGO_ENCODED_RUSTFLAGS = "-Ctarget-feature=+crt-static"
        })
    end
    os.execv(cargo.program, args, {envs = envs})
    if operation == "build" then
        local built = path.join(targetdir, triple, profile == "dev" and "debug" or profile)
        local filename = target:is_plat("windows") and "octagram_query_core.lib" or "liboctagram_query_core.a"
        os.mkdir(path.directory(target:targetfile()))
        os.cp(path.join(built, filename), target:targetfile())
    end
end
