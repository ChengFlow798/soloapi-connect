import { SoloWelcome } from "@/components/soloapi/SoloWelcome";
import { useAccountSessionStartup } from "@/components/relay/accounts/useAccountSessionStartup";

/** The customer application only connects supported clients to SoloAPI. */
export default function App() {
  useAccountSessionStartup();
  return <main className="solo-app" aria-label="SoloAPI 模型接入助手"><SoloWelcome /></main>;
}
