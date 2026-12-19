# Offline narration in HashGentic

The 1.6.5 release executable contains a Rust speech engine and four neural voices. Narration runs on the CPU and works without a chat model, API key or network connection. Development builds can differ.

## Make a first recording

Save a short UTF-8 file named `script.txt` in your working directory.

```text
[curious] Where did the afternoon go?
[warm] We finished the last scene just in time.
```

Run the following command with a new output filename.

```sh
hashgentic --voice en-us --voice-sample script.txt --voice-output take-one.wav
```

| Voice | Locale |
| --- | --- |
| US English | `en-us` |
| British English | `en-gb` |
| Spanish from Spain | `es-es` |
| Italian | `it-it` |

Match the script language to the voice. Use `--voice-pace 0.95` for a slower take. Valid pace values range from 0.80 to 1.20. Each script can contain up to 3,000 UTF-8 bytes.

The output is a 48 kHz, 24-bit stereo WAV. Existing files are preserved. If the command fails, check the output folder, choose a new filename and run `hashgentic --capabilities`. For attribution run `hashgentic --voice-credits`.

[HashGentic documentation](README.md) · [Command reference](GUIDE.md#commands) · [Security](SECURITY.md)
