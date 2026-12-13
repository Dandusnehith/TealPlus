# Teal TX for Visual Studio Code

Provides `.TX`/`.tx` file association, syntax highlighting, bracket and comment support, and starter snippets. It does not include a language server, formatter, debugger, or compiler.

## Package and install locally

With Node.js and Visual Studio Code CLI installed:

```powershell
cd editors/vscode-teal-tx
npx --yes @vscode/vsce package
code --install-extension .\teal-tx-language-support-0.2.0.vsix
```

Open a `.TX` file and use the `Teal TX` language mode. The Teal CLI remains responsible for syntax checking and execution:

```powershell
teal tx check .\main.TX
teal tx run .\main.TX
teal tx test .\tests\basic.TX
teal tx eval 'print(2 ** 10);'
```
