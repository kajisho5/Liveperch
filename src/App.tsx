// The window is empty for now: only the mark and the name, where the approved mock-ups put
// them (docs/design/screens/P1-Calm.png, top left). The screens are built from issue #12 on.
import symbol from "../assets/logo/symbol-white.svg";

export function App() {
  return (
    <main className="h-full">
      <header className="flex items-center gap-3 px-7 pt-7">
        <img src={symbol} alt="" width={26} height={26} />
        <h1 className="m-0 text-[15px] font-semibold leading-none">Liveperch</h1>
      </header>
    </main>
  );
}
