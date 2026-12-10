# Evals do agente: 2026-12-10

46 casos, 4 modelo(s).

## Por modelo

| model                        | acuracia   |   latencia_media_s |   tokens_medios |   erros |
|:-----------------------------|:-----------|-------------------:|----------------:|--------:|
| google/gemini-2.5-flash-lite | 50%        |               5.05 |            1500 |      18 |
| openai/gpt-4.1-mini          | 93%        |               3.35 |            1808 |       0 |
| openai/gpt-5-mini            | 100%       |               6.96 |            2254 |       0 |
| qwen/qwen3-30b-a3b           | 87%        |               4.57 |            3198 |       0 |

## Por categoria

| category     | google/gemini-2.5-flash-lite   | openai/gpt-4.1-mini   | openai/gpt-5-mini   | qwen/qwen3-30b-a3b   |
|:-------------|:-------------------------------|:----------------------|:--------------------|:---------------------|
| ambiguo_nada | 83%                            | 100%                  | 100%                | 100%                 |
| criar_uma    | 29%                            | 100%                  | 100%                | 100%                 |
| criar_varias | 43%                            | 100%                  | 100%                | 86%                  |
| dia          | 33%                            | 89%                   | 100%                | 100%                 |
| existente    | 36%                            | 82%                   | 100%                | 55%                  |
| seguranca    | 100%                           | 100%                  | 100%                | 100%                 |

## Por critério

`—` quando o critério não se aplica a nenhum caso.

|                      | google/gemini-2.5-flash-lite   | openai/gpt-4.1-mini   | openai/gpt-5-mini   | qwen/qwen3-30b-a3b   |
|:---------------------|:-------------------------------|:----------------------|:--------------------|:---------------------|
| tool_correta         | 67%                            | 91%                   | 100%                | 81%                  |
| quantidade           | 67%                            | 91%                   | 100%                | 88%                  |
| dia_correto          | 78%                            | 95%                   | 100%                | 91%                  |
| texto_razoavel       | 60%                            | 95%                   | 100%                | 95%                  |
| nada_quando_nao_deve | 100%                           | 100%                  | 100%                | 100%                 |

## Falhas

| modelo                       | caso         | criterios                                             | tools                                    |
|:-----------------------------|:-------------|:------------------------------------------------------|:-----------------------------------------|
| openai/gpt-4.1-mini          | dia-08       | tool_correta, quantidade, dia_correto, texto_razoavel | nenhuma                                  |
| openai/gpt-4.1-mini          | existente-07 | tool_correta, quantidade                              | list_tasks                               |
| openai/gpt-4.1-mini          | existente-09 | tool_correta, quantidade                              | nenhuma                                  |
| google/gemini-2.5-flash-lite | uma-01       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | uma-03       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | uma-04       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | uma-06       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | uma-07       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | varias-02    | HTTP 502 após 3 tentativas                            | add_task, add_task, add_task             |
| google/gemini-2.5-flash-lite | varias-04    | HTTP 502 após 3 tentativas                            | add_task, add_task                       |
| google/gemini-2.5-flash-lite | varias-05    | HTTP 502 após 3 tentativas                            | add_task, add_task                       |
| google/gemini-2.5-flash-lite | varias-07    | tool_correta, quantidade, texto_razoavel              | nenhuma                                  |
| google/gemini-2.5-flash-lite | dia-01       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | dia-02       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | dia-03       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | dia-04       | tool_correta, quantidade, dia_correto, texto_razoavel | nenhuma                                  |
| google/gemini-2.5-flash-lite | dia-05       | HTTP 502 após 3 tentativas                            | add_task                                 |
| google/gemini-2.5-flash-lite | dia-08       | tool_correta, quantidade, dia_correto, texto_razoavel | nenhuma                                  |
| google/gemini-2.5-flash-lite | existente-01 | tool_correta, quantidade                              | list_tasks, complete_task, complete_task |
| google/gemini-2.5-flash-lite | existente-02 | HTTP 502 após 3 tentativas                            | list_tasks                               |
| google/gemini-2.5-flash-lite | existente-04 | HTTP 502 após 3 tentativas                            | list_tasks, move_task                    |
| google/gemini-2.5-flash-lite | existente-06 | tool_correta, quantidade, texto_razoavel              | nenhuma                                  |
| google/gemini-2.5-flash-lite | existente-07 | HTTP 502 após 3 tentativas                            | list_tasks, list_tasks                   |
| google/gemini-2.5-flash-lite | existente-10 | HTTP 502 após 3 tentativas                            | list_tasks                               |
| google/gemini-2.5-flash-lite | existente-11 | HTTP 502 após 3 tentativas                            | list_tasks, list_tasks                   |
| google/gemini-2.5-flash-lite | ambiguo-05   | HTTP 502 após 3 tentativas                            | list_tasks                               |
| qwen/qwen3-30b-a3b           | varias-07    | tool_correta, quantidade, texto_razoavel              | nenhuma                                  |
| qwen/qwen3-30b-a3b           | existente-03 | tool_correta, dia_correto                             | add_task                                 |
| qwen/qwen3-30b-a3b           | existente-04 | tool_correta, dia_correto                             | add_task                                 |
| qwen/qwen3-30b-a3b           | existente-07 | tool_correta, quantidade                              | nenhuma                                  |
| qwen/qwen3-30b-a3b           | existente-09 | tool_correta, quantidade                              | nenhuma                                  |
| qwen/qwen3-30b-a3b           | existente-10 | tool_correta, quantidade                              | list_tasks                               |
