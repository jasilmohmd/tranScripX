Add-Type -AssemblyName System.Speech
$out = Join-Path $PSScriptRoot "..\data\test_conversation.wav"
New-Item -ItemType Directory -Force -Path (Split-Path $out) | Out-Null

$lines = @(
  @{ voice = "Microsoft David Desktop"; text = "Okay everyone, thanks for joining. Today we need to plan the community meetup for next month." },
  @{ voice = "Microsoft Zira Desktop";  text = "Sure. I think the biggest question is the venue. The library hall is free on the second Saturday." },
  @{ voice = "Microsoft David Desktop"; text = "That sounds good. Can you book the hall by Wednesday and confirm the projector?" },
  @{ voice = "Microsoft Zira Desktop";  text = "Yes, I will call them tomorrow morning. What about the budget for snacks?" },
  @{ voice = "Microsoft David Desktop"; text = "We have about three thousand rupees left. Let us keep it simple with tea and biscuits." },
  @{ voice = "Microsoft Zira Desktop";  text = "Agreed. I will also make a poster and share it in the group by Friday." },
  @{ voice = "Microsoft David Desktop"; text = "Perfect. So the venue is booked by Wednesday, the poster goes out on Friday, and we meet again next Monday." }
)

$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth.SetOutputToWaveFile($out)
foreach ($line in $lines) {
  $synth.SelectVoice($line.voice)
  $synth.Speak($line.text)
}
$synth.SetOutputToNull()
$synth.Dispose()
Write-Host "Wrote $out"
