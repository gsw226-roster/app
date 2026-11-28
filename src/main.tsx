import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { Notch } from "./Notch";
import "./styles.css";

const notch = new URLSearchParams(location.search).get("view") === "notch";
if (notch) document.documentElement.classList.add("notch-view");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {notch ? <Notch /> : <App />}
  </React.StrictMode>,
);
