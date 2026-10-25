import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App";

createRoot(document.getElementById("wurzel")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
