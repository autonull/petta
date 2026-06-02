(= (initMemory)
   (progn (println! "Initializing memory")
          (configure maxFeedback 50000)
          (configure maxRecallItems 20)
          (configure maxEpisodeRecallLines 20)
          (configure maxHistory 30000)
          (configure embeddingprovider Local) ;OpenAI or Local
          (if (== (eval (embeddingprovider)) Local)
              () _)))

(= (getPrompt)
   (read-file (library omegaclaw ./memory/prompt.txt)))

(= (getHistory)
   (read_file_tail (library omegaclaw ./memory/history.metta) (eval (maxHistory))))

(= (addToHistory $lastmessage $response $sexpr $msgnew)
   (if $msgnew
       (if (== (get-state &error) ())
           (appendToHistory ((get_time_as_string) (newline) "HUMAN_MESSAGE: " $lastmessage (newline) $response (newline)))
           (appendToHistory ((get_time_as_string) (newline) "HUMAN_MESSAGE: " $lastmessage (newline) $response (newline) ERROR_FEEDBACK: (get-state &error))))
       (if (== (get-state &error) ())
           (appendToHistory ((get_time_as_string) (newline) $response (newline)))
           (appendToHistory ((get_time_as_string) (newline) $response (newline) ERROR_FEEDBACK: (get-state &error))))))

(= (embed $str)
   (if (== (eval (embeddingprovider)) Local)
       (call-embedding (string-safe $str) (eval (embeddingprovider)))
       (useGPTEmbedding (string-safe $str))))

(= (appendToHistory $addition)
   (append-file (library omegaclaw ./memory/history.metta) (swrite $addition)))

(= (remember $str)
   (progn (vector-remember $str (embed $str) (get_time_as_string))
          REMEMBER-SUCCESS))

(= (query $str)
   (vector-query (embed $str) (eval (maxRecallItems))))

(= (episodes $time)
   (around-time $time (eval (maxEpisodeRecallLines))))
