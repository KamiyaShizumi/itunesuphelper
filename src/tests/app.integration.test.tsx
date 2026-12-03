// SPDX-License-Identifier: GPL-3.0-or-later

import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { App } from "@/App.tsx";
import { createMockBackend } from "@ipc/mock.ts";

function renderApp() {
  const backend = createMockBackend({ stageDelayMs: 5 });
  const user = userEvent.setup();
  const rendered = render(<App backend={backend} />);
  return { backend, user, ...rendered };
}

async function selectMockOutputOnExport(user: ReturnType<typeof userEvent.setup>) {
  const dialog = await screen.findByRole("dialog", { name: "选择输出目录" });
  await user.click(within(dialog).getByRole("button", { name: /Mock Exports/i }));
  await user.click(within(dialog).getByRole("button", { name: "选择此目录" }));
}

describe("iTunes Upload Helper M3 Frontend Integration", () => {
  it("keeps the queue responsive and waits for discovery before exporting", async () => {
    const backend = createMockBackend();
    const invoke = backend.invoke.bind(backend);
    let waitForDiscovery: Promise<void> | undefined;
    backend.invoke = async (command, request) => {
      if (command === "discover_inputs") await waitForDiscovery;
      return invoke(command, request);
    };
    const user = userEvent.setup();
    render(<App backend={backend} />);

    await user.click(await screen.findByRole("button", { name: "Concert 单曲" }));
    await screen.findByText("Concert.flac");
    const add = screen.getByRole("button", { name: "添加文件或文件夹" });
    const exportButton = screen.getByRole("button", { name: "导出 1 个文件" });
    expect(exportButton).toBeEnabled();

    let finishDiscovery = () => {};
    waitForDiscovery = new Promise<void>((resolve) => { finishDiscovery = resolve; });
    await user.click(add);
    const browser = await screen.findByRole("dialog", { name: "选择音频文件或文件夹" });
    await user.click(within(browser).getByRole("button", { name: /Mock Audio/i }));
    await user.click(within(browser).getByRole("button", { name: /Mixed/i }));
    await user.click(within(browser).getByRole("button", { name: "导入当前文件夹" }));
    expect(screen.getByText("正在识别音频…")).toHaveAttribute("role", "status");
    expect(exportButton).toBeDisabled();
    expect(add).toBeEnabled();

    finishDiscovery();
    expect(await screen.findByRole("button", { name: "导出 4 个文件" })).toBeEnabled();
    expect(screen.queryByText("正在识别音频…")).toBeNull();
  });

  it("never renders native <select> or <input type='file'> controls, supports breadcrumbs + auto preset toggling", async () => {
    const { user, container } = renderApp();

    // Open input path browser and navigate using breadcrumbs
    await user.click(await screen.findByRole("button", { name: "添加文件或文件夹" }));
    const browser = await screen.findByRole("dialog", { name: "选择音频文件或文件夹" });
    await user.click(within(browser).getByRole("button", { name: /Mock Audio/i }));
    await user.click(within(browser).getByRole("button", { name: /Mixed/i }));
    expect(within(browser).getByRole("button", { name: "根目录" })).toBeInTheDocument();
    await user.click(within(browser).getByRole("button", { name: "导入当前文件夹" }));

    expect(await screen.findByText("Studio.wav")).toBeInTheDocument();
    expect(screen.getByText("Interlude.mp3")).toBeInTheDocument();
    expect(screen.getByText(/Unreadable\.wav/)).toBeInTheDocument();

    // Override Studio.wav manually to aac_high
    await user.click(screen.getByRole("button", { name: "为 Studio.wav 选择转换模式" }));
    await user.click(screen.getByRole("option", { name: "有损 AAC，高压缩率 (96 kbps 自适应)" }));

    // Toggle automatic_preset off in Settings: Interlude.mp3 (auto) flips to Lossless, Studio.wav (manual) stays aac_high
    await user.click(screen.getByRole("button", { name: "设置" }));
    const settingsDialog = await screen.findByRole("dialog", { name: "设置" });
    const autoSwitch = within(settingsDialog).getByRole("switch", { name: /根据源音频自动选择转换模式/ });
    expect(autoSwitch).toHaveAttribute("aria-checked", "true");
    await user.click(autoSwitch);
    await waitFor(() => expect(autoSwitch).toHaveAttribute("aria-checked", "false"));
    const closeButtons = within(settingsDialog).getAllByRole("button", { name: "关闭" });
    await user.click(closeButtons[0]!);

    expect(screen.getByRole("button", { name: "为 Interlude.mp3 选择转换模式" })).toHaveTextContent("无损 (ALAC)");
    expect(screen.getByRole("button", { name: "为 Studio.wav 选择转换模式" })).toHaveTextContent("有损 AAC，高压缩率 (96 kbps 自适应)");

    expect(container.querySelectorAll("select")).toHaveLength(0);
    expect(container.querySelectorAll('input[type="file"]')).toHaveLength(0);
  });

  it("handles 32->24 bit ALAC precision confirmation and shows comparison matrix + degraded status in Tier 2", async () => {
    const { user } = renderApp();
    await user.click(await screen.findByRole("button", { name: "添加文件或文件夹" }));
    const browser = await screen.findByRole("dialog", { name: "选择音频文件或文件夹" });
    await user.click(within(browser).getByRole("button", { name: /Mock Audio/i }));
    await user.click(within(browser).getByRole("button", { name: /Mixed/i }));
    await user.click(within(browser).getByRole("checkbox", { name: "选择 Studio 32-bit.wav" }));
    await user.click(within(browser).getByRole("button", { name: "导入所选 (1)" }));

    await user.click(screen.getByRole("button", { name: "导出 1 个文件" }));
    await selectMockOutputOnExport(user);

    const preflight = await screen.findByRole("dialog", { name: "导出前确认" });
    expect(within(preflight).getByText(/有效位深: 32 → 24/)).toBeInTheDocument();
    await user.click(within(preflight).getByRole("button", { name: "继续转换" }));
    await user.click(within(preflight).getByRole("button", { name: "开始导出 (1)" }));

    expect(await screen.findByText("转换完成，有提示项")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Studio 32-bit\.wav/ }));
    expect(screen.getAllByText(/已降级/).length).toBeGreaterThan(0);
    expect(screen.getByText("已确认精度调整")).toBeInTheDocument();
    expect(screen.getByText("32-bit")).toBeInTheDocument();
    expect(screen.getByText("24-bit")).toBeInTheDocument();
  });

  it("displays exact SPEC §6 200 MB copy across all 3 presets and isolates high-compression failure", async () => {
    const { user } = renderApp();

    await user.click(await screen.findByRole("button", { name: "Size limits 超限样例" }));
    expect(await screen.findByText("Long session.flac")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "移除 Concert.flac" }));

    await user.click(screen.getByRole("button", { name: "导出 1 个文件" }));
    await selectMockOutputOnExport(user);

    // 1. Lossless 200 MB exact copy
    let preflight = await screen.findByRole("dialog", { name: "导出前确认" });
    expect(
      within(preflight).getByText(
        '"Long session.flac"音频文件超出iTunes单份音频文件的200MB大小限制，我们建议你调整至有损模式。但你若坚持，我们也会为你转换。',
      ),
    ).toBeInTheDocument();

    await user.click(within(preflight).getByRole("button", { name: /调整至建议模式/ }));

    // 2. AAC Low 200 MB exact copy
    preflight = await screen.findByRole("dialog", { name: "导出前确认" });
    expect(
      within(preflight).getByText(
        '"Long session.flac"音频文件超出iTunes单份音频文件的200MB大小限制，我们建议你调整至有损高压缩率模式。但你若坚持，我们也会为你转换。',
      ),
    ).toBeInTheDocument();

    await user.click(within(preflight).getByRole("button", { name: /调整至建议模式/ }));

    // 3. AAC High 200 MB exact copy (no further suggestion)
    preflight = await screen.findByRole("dialog", { name: "导出前确认" });
    expect(
      within(preflight).getByText(
        '"Long session.flac"音频文件超出iTunes单份音频文件的200MB大小限制，我们无法提供更多建议。但你若坚持，我们也会为你转换。',
      ),
    ).toBeInTheDocument();
    expect(within(preflight).queryByRole("button", { name: /调整至建议模式/ })).not.toBeInTheDocument();

    await user.click(within(preflight).getByRole("button", { name: "继续转换" }));
    await user.click(within(preflight).getByRole("button", { name: "开始导出 (1)" }));

    expect(await screen.findByText("转换完成，有文件失败")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Long session\.flac/ }));
    expect(screen.getByText(/尝试降低码率后仍超过 200 MB，未保存此文件。/)).toBeInTheDocument();
  });

  it("handles mid-job final confirmation, three-tier completion expansion, expand-all, and open_output_directory", async () => {
    const { user } = renderApp();
    await user.click(await screen.findByRole("button", { name: "Concert 单曲" }));
    await user.click(screen.getByRole("button", { name: "导出 1 个文件" }));
    await selectMockOutputOnExport(user);

    const finalDialog = await screen.findByRole("dialog", { name: "导出文件超过 200 MB" });
    expect(within(finalDialog).getByText(/201,100,004 B/)).toBeInTheDocument();
    await user.click(within(finalDialog).getByRole("button", { name: "仍然保存" }));

    expect(await screen.findByText("转换完成，有提示项")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "打开输出路径" }));
    expect(await screen.findByText(/已在系统文件管理器中打开：C:\/Mock Exports/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "展开全部" }));
    expect(screen.getAllByText(/无损已验证/).length).toBeGreaterThan(0);
    expect(screen.getByText("已确认超 200 MB 导出")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "查看完整 FFmpeg 命令" }));
    expect(screen.getAllByText(/mock-ffmpeg/).length).toBeGreaterThan(0);
  });

  it("handles high-compression retry, missing tag warning, and batch cancellation preserving committed items", async () => {
    const { user } = renderApp();

    // Load Mixed (Studio.wav + Interlude.mp3 + Studio 32-bit.wav) and remove Studio 32-bit.wav
    await user.click(await screen.findByRole("button", { name: "Mixed 混合目录" }));
    await user.click(await screen.findByRole("button", { name: "移除 Studio 32-bit.wav" }));

    // Export Interlude.mp3 in default aac_low -> missing CUSTOM_NOTE tag warning
    await user.click(screen.getByRole("button", { name: "移除 Studio.wav" }));
    await user.click(screen.getByRole("button", { name: "导出 1 个文件" }));
    await selectMockOutputOnExport(user);

    expect(await screen.findByText("转换完成，有提示项")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "展开全部" }));
    expect(screen.getByText(/缺失字段：CUSTOM_NOTE/)).toBeInTheDocument();

    // Return to queue, load Studio.wav + Concert.flac, cancel when Concert.flac pauses for final confirmation
    await user.click(screen.getByRole("button", { name: "返回队列" }));
    await user.click(screen.getByRole("button", { name: "清空队列" }));

    await user.click(await screen.findByRole("button", { name: "添加文件或文件夹" }));
    const browser = await screen.findByRole("dialog", { name: "选择音频文件或文件夹" });
    await user.click(within(browser).getByRole("button", { name: /Mock Audio/i }));
    await user.click(within(browser).getByRole("button", { name: /Mixed/i }));
    await user.click(within(browser).getByRole("checkbox", { name: "选择 Studio.wav" }));
    await user.click(within(browser).getByRole("button", { name: "导入所选 (1)" }));

    await user.click(screen.getByRole("button", { name: "添加文件或文件夹" }));
    const browser2 = await screen.findByRole("dialog", { name: "选择音频文件或文件夹" });
    await user.click(within(browser2).getByRole("button", { name: /Mock Audio/i }));
    await user.click(within(browser2).getByRole("button", { name: /Size limits/i }));
    await user.click(within(browser2).getByRole("checkbox", { name: "选择 Concert.flac" }));
    await user.click(within(browser2).getByRole("button", { name: "导入所选 (1)" }));

    await user.click(screen.getByRole("button", { name: "导出 2 个文件" }));
    await screen.findByRole("dialog", { name: "导出文件超过 200 MB" });
    // Cancel job while paused on Concert.flac -> Studio.wav remains completed
    await user.click(screen.getByRole("button", { name: "取消任务" }));

    expect(await screen.findByText("已取消转换")).toBeInTheDocument();
    expect(screen.getByText(/成功: 1/)).toBeInTheDocument();
    expect(screen.getByText(/已取消: 1/)).toBeInTheDocument();
  });

  it("supports settings storage cleanup, language switching, and About GPLv3 offline view", async () => {
    const { user } = renderApp();
    await user.click(await screen.findByRole("button", { name: "设置" }));
    const settingsDialog = await screen.findByRole("dialog", { name: "设置" });

    // Switch language to English
    await user.click(within(settingsDialog).getByRole("radio", { name: "English" }));
    expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();

    // Clean all non-essential cache
    await user.click(screen.getByRole("button", { name: "Clean All Caches" }));
    const confirmDialog = await screen.findByRole("dialog", { name: "Clean Caches?" });
    await user.click(within(confirmDialog).getByRole("button", { name: "Clean Now" }));
    expect(await screen.findByText(/Freed 1\.22 MB/)).toBeInTheDocument();

    // Open About dialog
    await user.click(screen.getByRole("button", { name: "About iTunes Upload Helper" }));
    const aboutDialog = await screen.findByRole("dialog", { name: "About iTunes Upload Helper" });
    const devLink = within(aboutDialog).getByRole("link", { name: "KamiyaShizumi" });
    expect(devLink).toHaveAttribute("href", "https://github.com/KamiyaShizumi");
    expect(within(aboutDialog).getByText("GPL-3.0-or-later")).toBeInTheDocument();
    expect(within(aboutDialog).getByText("Software Version")).toBeInTheDocument();
    expect(within(aboutDialog).getByText("Build Time")).toBeInTheDocument();
    expect(within(aboutDialog).queryByText("Build Type / Target")).not.toBeInTheDocument();
    expect(within(aboutDialog).getByText("Copyright (C) 2026 KamiyaShizumi and contributors")).toBeInTheDocument();
    await user.click(within(aboutDialog).getByRole("button", { name: "View Full GPLv3 License" }));
    expect(within(aboutDialog).getByText(/GNU GENERAL PUBLIC LICENSE/)).toBeInTheDocument();
  });

  it("shows the requested Chinese About labels and license notice", async () => {
    const { user } = renderApp();
    await user.click(await screen.findByRole("button", { name: "设置" }));
    const settings = within(screen.getByRole("dialog", { name: "设置" }));
    await user.click(settings.getByRole("button", { name: /关于/ }));
    const about = within(await screen.findByRole("dialog", { name: /关于/ }));

    expect(about.getByText("软件版本")).toBeInTheDocument();
    expect(about.getByText("构建时间")).toBeInTheDocument();
    expect(about.queryByText("构建类型 / 目标架构")).not.toBeInTheDocument();
    expect(about.getByText(
      "本程序依据 GNU General Public License 第 3 版或任何后续版本（GPL-3.0-or-later）发布。",
    )).toBeInTheDocument();
  });
});
