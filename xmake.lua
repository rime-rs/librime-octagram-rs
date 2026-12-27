set_project("librime-octagram-rs")
set_version("0.1.0")
set_xmakever("3.1.0")
add_rules("mode.debug", "mode.release")

option("adapter")
    set_default("none")
    set_values("none", "official", "evo")
    set_showmenu(true)
    set_description("Build the portable core alone or one matching native ABI adapter")
option_end()

option("rime_source")
    set_showmenu(true)
    set_description("Matching librime source checkout (required for a native adapter)")
option_end()

option("rime_build")
    set_showmenu(true)
    set_description("Matching librime build directory containing rime/build_config.h")
option_end()

option("boost_include")
    set_showmenu(true)
    set_description("Boost include directory matching the native librime build")
option_end()

option("dependency_include")
    set_showmenu(true)
    set_description("Optional additional dependency include directory (e.g. glog)")
option_end()

option("rime_libdir")
    set_showmenu(true)
    set_description("Directory containing the corresponding Unix shared librime")
option_end()

option("adapter_linkage")
    set_default("auto")
    set_values("auto", "static", "shared")
    set_showmenu(true)
    set_description("auto: static on Windows, shared on Unix")
option_end()

option("gc_sections")
    set_default(true)
    set_showmenu(true)
    set_description("Discard unreferenced linker sections in Linux shared plugins")
option_end()

-- Cargo targets use a custom build hook, so publish the actual archive
-- explicitly rather than relying on implicit C/C++ object inheritance.
rule("octagram.core_link")
    on_config(function(target)
        local core = assert(target:dep("octagram-core"))
        target:add("linkdirs", path.absolute(path.directory(core:targetfile())), {public = true})
        target:add("links", "octagram_query_core", {public = true})
    end)
rule_end()

-- Xmake is the project entry point; Cargo builds the Rust dependency graph.
target("octagram-core")
    set_kind("static")
    set_basename("octagram_query_core")
    on_build(function(target)
        import("octagram_cargo", {rootdir = path.join(os.projectdir(), "xmake")})
        octagram_cargo.build(target, "build")
    end)
target_end()

target("octagram-core-test")
    set_kind("phony")
    set_default(false)
    on_build(function(target)
        import("octagram_cargo", {rootdir = path.join(os.projectdir(), "xmake")})
        octagram_cargo.build(target, "test")
    end)
target_end()

local adapter = get_config("adapter") or "none"
if adapter ~= "none" then
    local kind = get_config("adapter_linkage") or "auto"
    if kind == "auto" then
        kind = is_plat("windows") and "static" or "shared"
    end
    target("octagram-" .. adapter)
        set_kind(kind)
        set_basename(kind == "shared" and "rime-octagram" or "octagram-" .. adapter)
        set_languages("c++17")
        add_files("platform/" .. adapter .. "/*.cc")
        add_includedirs("platform/" .. adapter)
        add_deps("octagram-core")
        add_rules("octagram.core_link")
        if is_plat("windows") then
            set_runtimes("MT")
            add_defines("_CRT_SECURE_NO_WARNINGS", "NOMINMAX", "BOOST_DLL_USE_STD_FS")
            add_cxflags("/Zc:__cplusplus", "/utf-8", {tools = {"cl", "clang_cl"}})
            add_syslinks("advapi32", "bcrypt", "ntdll", "userenv", "ws2_32", "crypt32", "synchronization")
        elseif is_plat("linux", "bsd") then
            add_cxflags("-fPIC", {tools = {"gcc", "clang"}})
            add_syslinks("pthread", "dl", "m")
        elseif is_plat("macosx") then
            add_cxflags("-fPIC", {tools = {"gcc", "clang"}})
            add_syslinks("System", "resolv")
        end
        on_load(function(target)
            local rime = get_config("rime_source")
            local configured = get_config("rime_build")
            local boost = get_config("boost_include")
            assert(rime and os.isfile(path.join(rime, "src", "rime", "gear", "grammar.h")),
                   "--rime_source must identify a matching librime checkout")
            if configured and not os.isfile(path.join(configured, "rime", "build_config.h"))
                and os.isfile(path.join(configured, "src", "rime", "build_config.h")) then
                configured = path.join(configured, "src")
            end
            assert(configured and os.isfile(path.join(configured, "rime", "build_config.h")),
                   "--rime_build must contain rime/build_config.h or src/rime/build_config.h")
            assert(boost and os.isfile(path.join(boost, "boost", "version.hpp")),
                   "--boost_include must identify the corresponding Boost headers")
            target:add("includedirs", path.join(rime, "src"), path.join(rime, "include"), configured, boost)
            local dependency = get_config("dependency_include")
            if dependency then
                assert(os.isdir(dependency), "--dependency_include must name a directory")
                target:add("includedirs", dependency)
            end
            if target:is_plat("windows") and target:is_shared() then
                raise("Windows librime does not support this modular C++ plugin ABI; build the static adapter for merged integration")
            end
            if target:is_shared() then
                local libs = get_config("rime_libdir")
                assert(libs and os.isdir(libs), "--rime_libdir must contain the matching shared librime")
                target:add("linkdirs", libs)
                target:add("links", "rime")
                if target:is_plat("linux") then
                    target:add("shflags", "-Wl,-z,defs", "-Wl,--exclude-libs,ALL",
                               "-Wl,--version-script=" .. path.absolute(path.join(os.projectdir(), "platform", adapter, "exports.map")),
                               {force = true})
                    if get_config("gc_sections") ~= false then
                        target:add("shflags", "-Wl,--gc-sections", {force = true})
                    end
                end
            end
        end)
    target_end()
end
target("octagram-core-ffi-test")
    set_kind("binary")
    set_default(false)
    set_languages("c++17")
    add_files("tests/core_ffi_smoke.cc")
    add_deps("octagram-core")
    add_rules("octagram.core_link")
    if is_plat("windows") then
        set_runtimes("MT")
        add_syslinks("advapi32", "bcrypt", "ntdll", "userenv", "ws2_32", "crypt32", "synchronization")
    elseif is_plat("linux", "bsd") then
        add_syslinks("pthread", "dl", "m")
    elseif is_plat("macosx") then
        add_syslinks("System", "resolv")
    end
target_end()
