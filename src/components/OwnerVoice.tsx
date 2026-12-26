import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "../lib/bridge";

const prompts = [
  "Өнөөдөр би компьютер дээрээ ажиллаж байна.",
  "Миний бичиг баримтуудыг хавтаснаас хайж өг.",
  "Тооны машинаа нээгээд дууны түвшнийг багасга.",
];

export function OwnerVoice({ listening }: { listening: boolean }) {
  const [ready, setReady] = useState(false);
  const [count, setCount] = useState(0);
  const [busy, setBusy] = useState("");
  const [note, setNote] = useState("");
  const [confirm, setConfirm] = useState(false);
  async function update(action: "info" | "download" | "enroll" | "erase") {
    setBusy(action);
    setNote("");
    setConfirm(false);
    try {
      const [available, size] = await invoke<[boolean, number]>("owner_voice", { action });
      setReady(available);
      setCount(size);
    } catch (error) {
      setNote(String(error));
    } finally {
      setBusy("");
    }
  }
  useEffect(() => { if (isTauriRuntime()) void update("info"); }, []);
  if (!isTauriRuntime()) return null;
  return (
    <section className="studio-surface p-4 rounded-2xl space-y-2 text-xs leading-relaxed">
      <h2 className="font-semibold text-sm">Эзний хоолойн шүүлтүүр · Туршилт</h2>
      <p>Өөрийн дуугаар 3 өгүүлбэр уншина. Дууны шинжийг зөвхөн энэ компьютер дээр шифрлэж хадгална. Бүртгэлийн бичлэгийг хадгалахгүй. Гурван удаа амжилттай давтсан ойролцоо командыг «Миний хэллэг» хэсэгт энэ компьютерт тогтооно. Профайл устгахад автоматаар сурсан хэллэгийг арилгана. Хоолой төстэй хүн эсвэл бичлэгийг андуурч болно.</p>
      {count === 3 ? <strong className="text-blue-700">Идэвхтэй · Таарахгүй яриаг команд болгохгүй.</strong>
        : <p className="rounded-xl bg-blue-50 p-3">{count + 1}/3 · «{prompts[count]}»</p>}
      {listening && <p>Бүртгэх эсвэл арилгахын өмнө сонсох горимыг түр зогсооно уу.</p>}
      <div className="flex flex-wrap gap-3 text-blue-700 font-medium">
        {!ready ? <button disabled={!!busy || listening} onClick={() => void update("download")}>
          {busy === "download" ? "Татаж байна…" : "Сонголттой загвар татах · 84 МБ"}
        </button> : count < 3 && <button disabled={!!busy || listening} onClick={() => void update("enroll")}>
          {busy === "enroll" ? "Одоо уншаад түр завсарлана уу…" : "Зөвшөөрч, энэ өгүүлбэрийг бичих"}
        </button>}
        {(count > 0 || note) && <button disabled={!!busy || listening} className="text-rose-700"
          onClick={() => confirm ? void update("erase") : setConfirm(true)}>
          {confirm ? "Профайлыг устгаж шүүлтүүрийг унтраах" : "Хоолойн профайл арилгах"}
        </button>}
        {confirm && <button onClick={() => setConfirm(false)}>Болих</button>}
      </div>
      <p role="status">{note}</p>
    </section>
  );
}
