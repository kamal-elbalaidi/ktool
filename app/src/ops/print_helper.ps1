param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('shell', 'image', 'text')]
    [string]$Mode,
    [Parameter(Mandatory = $true)]
    [string]$Path,
    [string]$Printer = '',
    [int]$TimeoutSec = 120
)

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

function Fail([string]$message) {
    [Console]::Error.WriteLine($message)
    exit 1
}

if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    Fail "File not found: $Path"
}

try {
    Add-Type -AssemblyName System.Drawing
} catch {
    Fail "System.Drawing is not available: $($_.Exception.Message)"
}

function Assert-Printer([string]$name) {
    if (-not $name) { return }
    try {
        $found = @(Get-CimInstance Win32_Printer -ErrorAction Stop | Where-Object { $_.Name -eq $name })
    } catch {
        # If the printer list itself is unavailable, let Windows report the error.
        return
    }
    if ($found.Count -eq 0) {
        Fail "Printer not found: $name"
    }
}

function Use-Printer($doc) {
    if (-not $Printer) { return }
    Assert-Printer $Printer
    $doc.PrinterSettings.PrinterName = $Printer
    if (-not $doc.PrinterSettings.IsValid) {
        throw "Printer not found: $Printer"
    }
}

function Get-FileText([string]$file) {
    $bytes = [System.IO.File]::ReadAllBytes($file)
    if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) {
        return [System.Text.Encoding]::UTF8.GetString($bytes, 3, $bytes.Length - 3)
    }
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xFF -and $bytes[1] -eq 0xFE) {
        return [System.Text.Encoding]::Unicode.GetString($bytes, 2, $bytes.Length - 2)
    }
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xFE -and $bytes[1] -eq 0xFF) {
        return [System.Text.Encoding]::BigEndianUnicode.GetString($bytes, 2, $bytes.Length - 2)
    }
    try {
        $utf8 = New-Object System.Text.UTF8Encoding($false, $true)
        return $utf8.GetString($bytes)
    } catch {
        return [System.Text.Encoding]::Default.GetString($bytes)
    }
}

function Draw-PrintLine($g, [string]$line, $font, $brush, $rtlFormat, $bounds, [int]$y, [int]$lineHeight) {
    # A line is right-to-left when its first strong character is Arabic or Hebrew.
    $first = [regex]::Match($line, '[\u0590-\u08FF\uFB50-\uFDFF\uFE70-\uFEFFA-Za-z]')
    $isRtl = $first.Success -and $first.Value -match '^[\u0590-\u08FF\uFB50-\uFDFF\uFE70-\uFEFF]$'
    if ($isRtl) {
        $rect = New-Object System.Drawing.RectangleF -ArgumentList ([float]$bounds.Left), ([float]$y), ([float]$bounds.Width), ([float]($lineHeight * 1.8))
        $g.DrawString($line, $font, $brush, $rect, $rtlFormat)
    } else {
        $g.DrawString($line, $font, $brush, [float]$bounds.Left, [float]$y)
    }
}

switch ($Mode) {
    'shell' {
        # PowerPoint, PDF and other document types expose registered "print"
        # and "printto" verbs; the shell starts the associated application with
        # its /p or /pt switch. Without a chosen printer the default one is used.
        if ($Printer) {
            Assert-Printer $Printer
        }
        try {
            if ($Printer) {
                $process = Start-Process -FilePath $Path -Verb PrintTo -ArgumentList ('"' + $Printer + '"') -PassThru -ErrorAction Stop
            } else {
                $process = Start-Process -FilePath $Path -Verb Print -PassThru -ErrorAction Stop
            }
        } catch {
            Fail "No print handler is registered for this file: $($_.Exception.Message)"
        }
        if ($null -ne $process) {
            $exited = $process.WaitForExit($TimeoutSec * 1000)
            if (-not $exited) {
                # Some readers stay open after spooling; the job has still been
                # handed over, so do not hold up the files queued behind it.
                Write-Output "handed-off"
            }
        }
        exit 0
    }
    'image' {
        $img = $null
        try { $img = [System.Drawing.Image]::FromFile($Path) } catch { Fail "Could not read image: $($_.Exception.Message)" }
        try {
            $doc = New-Object System.Drawing.Printing.PrintDocument
            $doc.DocumentName = [System.IO.Path]::GetFileName($Path)
            Use-Printer $doc
            $script:printImage = $img
            $doc.add_PrintPage({
                param($sender, $e)
                $picture = $script:printImage
                $bounds = $e.MarginBounds
                $scale = [Math]::Min($bounds.Width / $picture.Width, $bounds.Height / $picture.Height)
                $w = [int][Math]::Floor($picture.Width * $scale)
                $h = [int][Math]::Floor($picture.Height * $scale)
                $x = $bounds.Left + [int](($bounds.Width - $w) / 2)
                $y = $bounds.Top + [int](($bounds.Height - $h) / 2)
                $e.Graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $e.Graphics.DrawImage($picture, $x, $y, $w, $h)
                $e.HasMorePages = $false
            })
            $doc.Print()
        } catch {
            Fail "Image print failed: $($_.Exception.Message)"
        } finally {
            if ($null -ne $img) { $img.Dispose() }
        }
        exit 0
    }
    'text' {
        try {
            $text = Get-FileText $Path
            $text = $text -replace "`r`n", "`n"
            $text = $text -replace "`r", "`n"
            $script:printLines = @($text -split "`n")
            $script:printLineIndex = 0
            $script:printRemainder = ''
            # Courier New ships with Arabic and Latin glyphs, so mixed text and
            # code both stay readable and monospaced.
            $script:printFont = New-Object System.Drawing.Font("Courier New", 9.5)
            $script:printBrush = [System.Drawing.Brushes]::Black
            # Lines that start in Arabic are laid out right-to-left; the font
            # still shapes and mixes Latin runs inside them.
            $script:printRtl = New-Object System.Drawing.StringFormat
            $script:printRtl.FormatFlags = [System.Drawing.StringFormatFlags]::DirectionRightToLeft
            $doc = New-Object System.Drawing.Printing.PrintDocument
            $doc.DocumentName = [System.IO.Path]::GetFileName($Path)
            Use-Printer $doc
            $doc.add_PrintPage({
                param($sender, $e)
                $g = $e.Graphics
                $font = $script:printFont
                $brush = $script:printBrush
                $rtlFormat = $script:printRtl
                $bounds = $e.MarginBounds
                $lineHeight = [int][Math]::Ceiling($font.GetHeight($g)) + 3
                $lines = $script:printLines
                $index = $script:printLineIndex
                $charsPerLine = [Math]::Max(24, [int][Math]::Floor($bounds.Width / ($font.Size * 0.86)))
                $y = $bounds.Top
                $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
                while ($true) {
                    $line = $null
                    if ($script:printRemainder.Length -gt 0) {
                        $line = $script:printRemainder
                        $script:printRemainder = ''
                    } elseif ($index -lt $lines.Count) {
                        $line = [string]$lines[$index]
                        $index++
                        $line = $line -replace "`t", '    '
                    } else {
                        break
                    }
                    while ($line.Length -gt $charsPerLine) {
                        $piece = $line.Substring(0, $charsPerLine)
                        $line = $line.Substring($charsPerLine)
                        if ($y + $lineHeight -gt $bounds.Bottom) {
                            $script:printRemainder = $piece + $line
                            $script:printLineIndex = $index
                            $e.HasMorePages = $true
                            return
                        }
                        Draw-PrintLine $g $piece $font $brush $rtlFormat $bounds $y $lineHeight
                        $y += $lineHeight
                    }
                    if ($y + $lineHeight -gt $bounds.Bottom) {
                        $script:printRemainder = $line
                        $script:printLineIndex = $index
                        $e.HasMorePages = $true
                        return
                    }
                    Draw-PrintLine $g $line $font $brush $rtlFormat $bounds $y $lineHeight
                    $y += $lineHeight
                }
                $script:printLineIndex = $index
                $script:printRemainder = ''
                $e.HasMorePages = $false
            })
            $doc.Print()
        } catch {
            Fail "Text print failed: $($_.Exception.Message)"
        }
        exit 0
    }
}
