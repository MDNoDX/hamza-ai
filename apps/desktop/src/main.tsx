import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@hamza/ui/styles.css";
import "./app.css";
import { App } from "./App";
import { applyMotionPreference, readMotionPreference } from "./motion";

applyMotionPreference(readMotionPreference());

const root = document.getElementById("root");
if (!root) throw new Error("missing #root element");

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
