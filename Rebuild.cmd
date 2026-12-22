@echo off
setlocal DisableDelayedExpansion
pushd "%~dp0" || exit /b 1
set "CARGO_TARGET_DIR=%CD%\target"
set "CARGO_ENCODED_RUSTFLAGS=-Ctarget-feature=+crt-static--remap-path-prefix=%USERPROFILE%=user--remap-path-prefix=%CD%=project"
echo Compiling the two resource-free game templates...
cargo build --release --locked || goto fail
echo Compiling the offline builder...
cargo build --release --locked --manifest-path builder\Cargo.toml || goto fail
copy /y "target\release\BuildLocal.exe" "BuildLocal.exe" >nul || goto fail
echo Created BuildLocal.exe. No APK required to compile.
popd
exit /b 0
:fail
echo Build failed. Check Rust stable x64 MSVC and Visual Studio C++ Build Tools.
popd
exit /b 1
