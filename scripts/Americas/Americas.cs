// Americas.exe: starts the game through larp, like Start.cmd (scripts\Start.ps1 with the remembered
// game folder). Lives in the project folder beside Start.cmd. Built with scripts\Americas\Build-Americas.ps1.
// Arguments go on to Start.ps1 (e.g. Americas.exe -New: choose the game folder again).
using System;
using System.Diagnostics;
using System.IO;
using System.Text;

static class Americas
{
    static int Main(string[] args)
    {
        Console.Title = "Americas (larp)";
        string project = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
        string script = Path.Combine(project, "scripts\\Start.ps1");
        if (!File.Exists(script))
        {
            return Fail("Americas.exe has to stay in the larp project folder (beside Start.cmd).\n" +
                        "Not found: " + script);
        }

        var command = new StringBuilder("-NoProfile -ExecutionPolicy Bypass -File ");
        command.Append(Quoted(script));
        foreach (string a in args) { command.Append(' ').Append(Quoted(a)); }

        var start = new ProcessStartInfo("powershell.exe", command.ToString());
        start.UseShellExecute = false;
        start.WorkingDirectory = project;
        int code;
        try
        {
            using (Process p = Process.Start(start))
            {
                p.WaitForExit();
                code = p.ExitCode;
            }
        }
        catch (Exception e)
        {
            return Fail("PowerShell could not be started: " + e.Message);
        }
        if (code != 0) { Wait(); }
        return code;
    }

    static int Fail(string text)
    {
        Console.ForegroundColor = ConsoleColor.Red;
        Console.WriteLine(text);
        Console.ResetColor();
        Wait();
        return 2;
    }

    static void Wait()
    {
        Console.WriteLine();
        Console.WriteLine("Press a key to close ...");
        try { Console.ReadKey(true); } catch (InvalidOperationException) { }
    }

    // An argument for powershell.exe's command line (the rules of CommandLineToArgvW).
    static string Quoted(string a)
    {
        if (a.Length > 0 && a.IndexOfAny(new[] { ' ', '\t', '"' }) < 0) { return a; }
        var s = new StringBuilder("\"");
        int slashes = 0;
        foreach (char c in a)
        {
            if (c == '\\') { slashes++; continue; }
            if (c == '"') { s.Append('\\', slashes * 2 + 1).Append('"'); }
            else { s.Append('\\', slashes).Append(c); }
            slashes = 0;
        }
        s.Append('\\', slashes * 2).Append('"');
        return s.ToString();
    }
}
