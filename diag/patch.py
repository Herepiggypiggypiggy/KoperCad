p='packaging/windows/novoelectric.iss'
s=open(p,encoding='utf-8').read()
def rep(a,b):
    global s
    assert a in s,a
    s=s.replace(a,b,1)
# What PowerShell saw, written to %TEMP%\kc-close.txt.
rep("""'if ($p.Count -gt 0) { $p | ForEach-Object { [void]$_.CloseMainWindow() }; ' +""",
    """'$f = Join-Path $env:TEMP kc-close.txt; Add-Content $f (''{0} found {1} of {2}, window {3}'' -f (Get-Date -Format HH:mm:ss.fff), $p.Count, @(Get-Process kopercad -ErrorAction SilentlyContinue).Count, ($p.MainWindowHandle -join '','')); ' +
    'if ($p.Count -gt 0) { $p | ForEach-Object { Add-Content $f (''asked to close: {0}'' -f $_.CloseMainWindow()) }; ' +""")
rep("""'$p | Where-Object { -not $_.HasExited } | Stop-Process -Force -ErrorAction SilentlyContinue }; exit 0"';""",
    """'Add-Content $f (''{0} still running after wait {1}'' -f (Get-Date -Format HH:mm:ss.fff), @($p | Where-Object { -not $_.HasExited }).Count); ' +
    '$p | Where-Object { -not $_.HasExited } | Stop-Process -Force -ErrorAction SilentlyContinue }; exit 0"';""")
rep("""  Result := Exec('powershell.exe', Cmd, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
""","""  Result := Exec('powershell.exe', Cmd, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  Log('DIAG close step ok=' + IntToStr(Ord(Result)) + ' code=' + IntToStr(Code));
""")
rep("""      Result := True;
    end;
end;""","""      Result := True;
      Log('DIAG locked ' + Name);
    end;
end;""")
rep("""  Result := AskUserToCloseApp(CloseRunningApp(WizardSilent), WizardSilent);
end;""","""  if AppIsLocked then Log('DIAG before close: locked') else Log('DIAG before close: free');
  Result := AskUserToCloseApp(CloseRunningApp(WizardSilent), WizardSilent);
end;""")
open(p,'w',encoding='utf-8').write(s)
