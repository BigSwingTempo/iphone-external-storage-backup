# Let an AI agent set up the app on your Mac

Use the same setup prompt with the assistant you already have. A **local agent with file and terminal tools** can check prerequisites, download the repository, build the app, and help launch it. A normal chat can guide you, but pasting a prompt alone does not give it access to your Mac.

You still handle Apple/GitHub sign-in, system permissions, connecting the phone, and approving the destination and first transfer. The app itself does not require an AI account. The source setup still needs the tools listed in the [README](../README.md).

## 1. Open a local agent

| Assistant | Where to use the prompt | If you only have ordinary chat |
| --- | --- | --- |
| **ChatGPT / OpenAI** | Use **Codex** with **This computer / Local**, or Codex CLI on your Mac. [Local environment guide](https://learn.chatgpt.com/docs/environments/modes). | Ask for guided instructions or switch to Codex with local tools. |
| **Claude / Anthropic** | Use **Claude Code** on your Mac, in its local terminal or desktop coding environment. [Claude Code guide](https://code.claude.com/docs/en/overview). | Use the prompt for step-by-step guidance; do not assume a regular conversation can execute commands. |
| **Gemini / Google** | Use **Gemini CLI** in a local Mac folder. [Gemini CLI guide](https://geminicli.com/docs/). | Use the prompt as a guided walkthrough. |
| **Grok / xAI** | Use **Grok Build** with execution on this Mac. [Grok Build guide](https://docs.grok.com/build/overview). | Use the prompt for guidance; a chat or cloud coding session is not automatically local. |
| **GitHub Copilot** | Use **Copilot CLI** in a local Mac folder. [Copilot CLI guide](https://docs.github.com/en/copilot/how-tos/copilot-cli/use-copilot-cli/overview). | Switch to a local coding environment or follow guided instructions. |
| **Cursor** | Open a local folder in your installed Cursor editor and use its Agent with local terminal tools. Check the product's current [download and documentation links](https://cursor.com/download). | Avoid a cloud-only agent for hardware setup. |
| **Other models: DeepSeek, Qwen, Llama, Mistral, etc.** | Use the prompt in a compatible agent host that you have explicitly allowed to run local file/terminal tools. The model name alone does not determine these capabilities. | Use guided mode. A local chat/model runner without tools cannot install the app for you. |

Product names, access plans, and interfaces can change. Follow the linked official setup instructions for your chosen assistant. These are prompt entry points, not a claim that the project has been installation-tested with every model or agent.

If you do not already have an agent installed, the [manual setup guide](../README.md#1-install-the-build-tools-once) may involve fewer steps than setting up an AI tool first.

## 2. Copy the setup prompt

Open **[the full setup prompt](prompts/setup-mac.txt)**, copy its contents, and paste it into your local agent. It is the same prompt for every provider, so the setup and data-preservation rules stay consistent.

If the agent can read this repository already, this shorter prompt works:

```text
Read docs/prompts/setup-mac.txt in this repository and carry out that local Mac
setup workflow. First confirm that your tools execute on my Mac, not in a cloud
workspace. Preserve existing files and any running transfer. Ask me to approve
the exact destination and the first 10-file test before transferring media.
```

If you have only a chat window and no local tools, add:

```text
You cannot operate my Mac. Guide me one short step at a time, wait for the result,
and never claim you ran a command or saw my phone. Help me interpret errors.
```

## 3. Check the result

A successful setup means the app was built or installed and can open on your Mac. It does **not** mean a backup has happened. The agent should tell you the app's location and any remaining steps, then help you connect the hardware. It must ask before the first transfer.

Keep your originals. After the small test finishes, open sample photos/videos on the drive and review failures before selecting a larger batch. If you share an error, remove personal filenames, device names, credentials, and photo contents first.
