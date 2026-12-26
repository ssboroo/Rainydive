import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "../lib/bridge";

type Bank = {
  enabled: boolean;
  counts: [string, number][];
  limit: number;
  warning: string | null;
};

export function SampleBank() {
  const [info, setInfo] = useState<Bank>();
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const [clear, setClear] = useState(false);

  async function update(action: "info" | "enable" | "disable" | "export" | "clear") {
    setBusy(true);
    setClear(false);
    setNote("");
    try {
      const [next, path] = await invoke<[Bank, string | null]>("sample_bank", { action });
      setInfo(next);
      if (path) setNote("Хуулбарыг хадгаллаа. " + path);
    } catch (error) {
      setNote(String(error));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (isTauriRuntime()) void update("info");
  }, []);
  if (!isTauriRuntime()) return null;
  const count = info?.counts.reduce((sum, [, n]) => sum + n, 0) ?? 0;
  return (
    <section className="studio-surface p-4 rounded-2xl space-y-3 text-xs text-gray-700">
      <div className="flex justify-between gap-2 items-center">
        <h2 className="text-sm font-semibold text-gray-950">Монгол командын сургалтын сан</h2>
        <button disabled={busy} onClick={() => void update("info")} className="text-blue-700">
          {count} дээж · Шинэчлэх
        </button>
      </div>
      <p className="leading-relaxed">Rainydive-ийн яриа танилтыг сайжруулахад зориулж доорх командын богино аудио болон автоматаар таньсан хэллэгийг Windows дээр шифрлэн хадгална. Ойр орчны дуу бичигдэж болзошгүй. Зөвхөн өөрийн дуугаар ашиглана уу. Сургалтын санг автоматаар илгээхгүй.</p>
      <label className="flex items-center gap-2 text-blue-800 font-medium">
        <input type="checkbox" checked={info?.enabled ?? false} disabled={busy || !info}
          onChange={e => void update(e.target.checked ? "enable" : "disable")} />
        Зөвшөөрч, энгийн командын дээжийг автоматаар хадгалах
      </label>
      <div className="grid grid-cols-2 gap-1.5">
        {info?.counts.map(([label, n]) => (
          <div key={label} className="rounded-lg bg-blue-50 flex justify-between gap-2 p-2">
            <span>{label}</span><span>{n}/{info.limit}</span>
          </div>
        ))}
      </div>
      <p>Дуудах нэртэй бичлэг, туршилтын горим, алдаатай үйлдлийг алгасна. Унтраавал шинэ дээж нэмэхгүй. Санг устгавал өмнө гаргасан хуулбар тусдаа үлдэнэ.</p>
      <details>
        <summary className="cursor-pointer font-medium">Хуулбар гаргах эсвэл санг устгах</summary>
        <p className="my-2">Хуулбар нь дуу хоолой агуулсан шифрлээгүй JSONL файл. Downloads хавтаст хадгалагдана. Зөвхөн хуваалцахыг хүсвэл өөрөө дамжуулна уу.</p>
        <div className="flex flex-wrap gap-3">
          <button className="text-blue-700" disabled={!count || busy} onClick={() => void update("export")}>Хуулбар гаргах</button>
          <button className="text-rose-700" disabled={!info || busy}
            onClick={() => clear ? void update("clear") : setClear(true)}>
            {clear ? "Унтрааж бүх дээжийг устгах" : "Санг устгах"}
          </button>
          {clear && <button onClick={() => setClear(false)}>Болих</button>}
        </div>
      </details>
      <p role="status" className="break-all">{note || info?.warning}</p>
    </section>
  );
}
