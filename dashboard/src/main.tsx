// DaVinci Deck entrypoint: self-hosted Archivo + JetBrains Mono (latin + latin-ext), één ontwerpbestand (deck.css),
// ondersteunt Regie (/), Presentator Tablet (/tablet) en losse monitoren (/monitors).
import "./fonts.css";
import "./deck.css";
import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";

const App = lazy(() => import("./App").then((m) => ({ default: m.App })));
const TabletApp = lazy(() => import("./tablet/Tablet").then((m) => ({ default: m.TabletApp })));

const pad = location.pathname;
const opTablet = /^\/tablet\/?$/.test(pad);
const opMonitors = /^\/monitors\/?$/.test(pad);
if (opTablet) document.title = "Tablet · uitslagavond-tv";
if (opMonitors) document.title = "Monitoren · uitslagavond-tv";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Suspense fallback={<div className="login-screen" />}>
      {opTablet ? <TabletApp /> : <App popoutMonitors={opMonitors} />}
    </Suspense>
  </StrictMode>,
);
