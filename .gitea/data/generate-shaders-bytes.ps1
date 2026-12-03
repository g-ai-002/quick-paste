# 生成 gpui-pre-windows 的 shaders_bytes.rs（预编译 HLSL 字节码的 Rust 常量）。
#
# 背景：gpui-pre-windows（依赖链 gpui-kit -> gpui-pre -> gpui-pre-platform ->
# gpui-pre-windows，版本随 gpui-kit 锁定）的 release 版要求在 Windows 主机上用
# fxc.exe 预编译 HLSL，其 build.rs 按 `#[cfg(target_os = "windows")]`（即主机平台）
# 门控，Linux 主机交叉编译时根本不会生成 OUT_DIR/shaders_bytes.rs，编译必失败。
# 本脚本用系统自带的 d3dcompiler_47.dll（D3DCompileFromFile，与 gpui 运行时
# debug 路径同款 API）产出等价的预编译字节码，供 build-cross.yml 注入 OUT_DIR。
#
# 用法（gpui-pre-windows 升级时重新生成）：
#   powershell -File .gitea/data/generate-shaders-bytes.ps1 `
#     -CrateSource <gpui-pre-windows-X.Y.Z 解压目录> `
#     -OutFile    .gitea/data/gpui-pre-windows-X.Y.Z/shaders_bytes.rs
# 命名/参数与该 crate build.rs 的 compile_shaders 完全对齐（模块列表、入口点、
# 着色模型 vs_4_1/ps_4_1、/O3 即优化级别 3）。
#Requires -Version 5.1

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$CrateSource,

    [Parameter(Mandatory = $true)]
    [string]$OutFile
)

$ErrorActionPreference = 'Stop'
$shaders = Join-Path $CrateSource 'src/shaders.hlsl'
if (!(Test-Path -LiteralPath $shaders -PathType Leaf)) {
    throw "找不到 shader 源文件：$shaders"
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

namespace GpuiShaderGen {
    public static class D3DCompiler {
        // pInclude 传 (ID3DInclude*)1 即 D3D_COMPILE_STANDARD_FILE_INCLUDE，
        // 用文件系统方式解析 #include。Flags1=0 即 D3DCOMPILE_OPTIMIZATION_LEVEL3，
        // 对应 fxc 的 /O3。
        [DllImport("d3dcompiler_47.dll", CharSet = CharSet.Unicode)]
        private static extern int D3DCompileFromFile(
            string pFileName,
            IntPtr pDefines,
            IntPtr pInclude,
            [MarshalAs(UnmanagedType.LPStr)] string pEntryPoint,
            [MarshalAs(UnmanagedType.LPStr)] string pTarget,
            int Flags1,
            int Flags2,
            out IntPtr ppCode,
            out IntPtr ppErrorMsgs);

        // 不走 ComImport 封送：D3DCompileFromFile 失败时可能不给 out COM 指针
        // 赋值，类型化封送会踩到未初始化指针；改用 IntPtr + 手读 vtable
        //（ID3DBlob 槽位：0 QueryInterface, 1 AddRef, 2 Release,
        //  3 GetBufferPointer, 4 GetBufferSize）。
        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        private delegate IntPtr GetBufferPointerFn(IntPtr self);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        private delegate uint GetBufferSizeFn(IntPtr self);

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        private delegate uint ReleaseFn(IntPtr self);

        private static void Release(IntPtr blob) {
            if (blob == IntPtr.Zero) { return; }
            IntPtr vtbl = Marshal.ReadIntPtr(blob);
            var release = (ReleaseFn)Marshal.GetDelegateForFunctionPointer(
                Marshal.ReadIntPtr(vtbl, 2 * IntPtr.Size), typeof(ReleaseFn));
            release(blob);
        }

        private static byte[] BlobBytes(IntPtr blob) {
            IntPtr vtbl = Marshal.ReadIntPtr(blob);
            var getPointer = (GetBufferPointerFn)Marshal.GetDelegateForFunctionPointer(
                Marshal.ReadIntPtr(vtbl, 3 * IntPtr.Size), typeof(GetBufferPointerFn));
            var getSize = (GetBufferSizeFn)Marshal.GetDelegateForFunctionPointer(
                Marshal.ReadIntPtr(vtbl, 4 * IntPtr.Size), typeof(GetBufferSizeFn));
            uint size = getSize(blob);
            byte[] bytes = new byte[size];
            Marshal.Copy(getPointer(blob), bytes, 0, unchecked((int)size));
            return bytes;
        }

        public static byte[] Compile(string fileName, string entryPoint, string target) {
            IntPtr code = IntPtr.Zero;
            IntPtr errors = IntPtr.Zero;
            try {
                int hr = D3DCompileFromFile(fileName, IntPtr.Zero, (IntPtr)1,
                    entryPoint, target, 0, 0, out code, out errors);
                if (hr != 0 || code == IntPtr.Zero) {
                    string detail;
                    if (errors != IntPtr.Zero) {
                        byte[] raw = BlobBytes(errors);
                        detail = System.Text.Encoding.UTF8.GetString(raw).TrimEnd('\0');
                    } else {
                        detail = string.Format("HRESULT=0x{0:X8}", hr);
                    }
                    throw new InvalidOperationException(
                        string.Format("编译 {0} 失败：{1}", entryPoint, detail));
                }
                return BlobBytes(code);
            } finally {
                Release(errors);
                Release(code);
            }
        }
    }
}
"@

# 与 gpui-pre-windows build.rs 的 modules 列表一致。
$modules = @(
    'quad', 'opaque_quad', 'shadow', 'path_tile',
    'underline', 'monochrome_sprite', 'subpixel_sprite', 'polychrome_sprite'
)

$parts = New-Object System.Text.StringBuilder
[void]$parts.AppendLine('// 由 .gitea/data/generate-shaders-bytes.ps1 生成：')
[void]$parts.AppendLine('// D3DCompileFromFile 编译 gpui-pre-windows crate 的 src/shaders.hlsl 的字节码，')
[void]$parts.AppendLine('// 供 build-cross.yml 注入 gpui-pre-windows 的 OUT_DIR（见其 release 路径的 include!）。')
[void]$parts.AppendLine('// 重新生成：powershell -File .gitea/data/generate-shaders-bytes.ps1 -CrateSource <crate 解压目录> -OutFile <本文件>')

foreach ($module in $modules) {
    foreach ($kind in @(
        @{ entry = 'vertex'; target = 'vs_4_1'; suffix = 'VERTEX_BYTES' },
        @{ entry = 'fragment'; target = 'ps_4_1'; suffix = 'FRAGMENT_BYTES' }
    )) {
        $entryPoint = '{0}_{1}' -f $module, $kind.entry
        $bytes = [GpuiShaderGen.D3DCompiler]::Compile($shaders, $entryPoint, $kind.target)
        $name = '{0}_{1}' -f $module.ToUpper(), $kind.suffix
        $hex = ($bytes | ForEach-Object { $_.ToString() }) -join ','
        [void]$parts.AppendLine('const ' + $name + ': &[u8] = &[' + $hex + '];')
        Write-Host "✅ $name（$($bytes.Length) 字节）"
    }
}

$outDir = Split-Path -Parent $OutFile
if ($outDir) {
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
}
# 统一 LF 行尾，避免 core.eol=lf 的仓库出现 CRLF 噪音。
$content = $parts.ToString() -replace "`r`n", "`n"
[System.IO.File]::WriteAllText($OutFile, $content, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "✅ 已生成 $OutFile"
