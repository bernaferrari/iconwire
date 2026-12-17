import "./style.css";
import { hydrateRoot, createRoot } from "react-dom/client";
import { Docs } from "./Docs";
const root = document.getElementById("root")!;
const app = <Docs path={location.pathname.replace(/\/$/, "")} />;
if (root.firstElementChild) hydrateRoot(root, app);
else createRoot(root).render(app);
