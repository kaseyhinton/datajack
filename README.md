<div align="center">

# ▓▒░ DATAJACK

**Jack in. Learn anything. Defend it from hackers.**

A cyberpunk terminal app that researches any topic, explains it at your level,
then makes you prove you remember it.

![DataJack explains black holes, then plays two review games on them](docs/demo.gif)

<sub>Real answers, with the waiting sped up.</sub>

</div>

## 🔌 Jack in

You need [Rust](https://rustup.rs) 1.89+ and [Claude Code](https://claude.com/product/claude-code), signed in.

```
git clone https://github.com/kaseyhinton/datajack
cd datajack
cargo install --path .
dj
```

## 🧠 What it does

- **Any topic,** researched on the web, with its sources.
- **Five levels:** Elementary, Moderate, Advanced, Professional, Elite. From curious kid to expert.
- **Books:** the main ideas of a classic, without the 400 pages.
- **Follow-ups, notes, quizzes and worked examples,** all in one place.
- **Saved topics** that tell you when it is time to review.

## 🕹️ The games

The hacker NULL is corrupting your files. Hank, who runs the Archive, needs you on the line.

| | |
| --- | --- |
| 💾 **Dead Sector Recovery** | Restore the words NULL wiped |
| 🔦 **Blackout** | Power's out. Write down all you remember |
| 🔥 **Firewall** | Defend your claim against three attacks |
| 📡 **Uplink** | Explain it to Pip, the new recruit |
| 🐴 **Trojan** | Find the planted lies, and fix them |

## 📎 Good to know

- It uses your own Claude plan, and counts towards its limits.
- Your notes never leave your computer. Topics, questions and most game answers go to Claude.
- Elementary is written for children, but it is not a parental filter.
- For the colours above, set `DATAJACK_COLORS=full`. Otherwise it wears your terminal's own.

[Full guide and keys](docs/guide.md) · [Why it teaches this way](docs/teaching-methods.md) · [Design decisions](docs/decisions.md) · [MIT license](LICENSE)
