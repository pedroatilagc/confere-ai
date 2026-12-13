import { createContext, useContext } from "react";
import type { Task } from "../types";

export const BoardOpenerContext = createContext<(task: Task) => void>(() => {});
export const useOpenBoard = () => useContext(BoardOpenerContext);
